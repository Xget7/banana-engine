//! A play session in one thread: a server and the clients connected to it,
//! each message delivered as soon as it's sent (docs/design/architecture/replication.md#run-modes-and-replication-rook-net).
//! The ends are the same [`ServerHost`] and [`ClientHost`] a threaded host
//! runs apart.

pub mod host;
pub mod server_thread;
pub mod threads;

use rook_dom::InstanceId;
use rook_lua_services::{StudioTestRequest, StudioTestRuntime};

use crate::session::host::{ClientHost, CloseReason, ServerHost};
use crate::{DataModel, EngineError, Options};

#[derive(Debug)]
pub struct Session {
    server: ServerHost,
    clients: Vec<ClientHost>,
    options: Options,
    studio_test: bool,
    studio_test_result: Option<String>,
}

impl DataModel {
    pub fn begin_studio_test(&mut self, args: &str) -> Result<(), EngineError> {
        self.runtime()
            .begin_studio_test(args)
            .map_err(EngineError::Lua)
    }
}

impl Session {
    /// Start a session around a server (its scripts already started).
    pub fn new(server: DataModel, options: Options) -> Self {
        let studio_test = server.runtime().studio_test_args().is_some();
        Self {
            server: ServerHost::new(server),
            clients: Vec::new(),
            options,
            studio_test,
            studio_test_result: None,
        }
    }

    pub fn studio_test_result(&self) -> Option<&str> {
        self.studio_test_result.as_deref()
    }

    /// Whether the session is stepped only when told (the default) rather
    /// than along with real time ([`ServerHost::set_lockstep`]).
    pub fn set_lockstep(&mut self, on: bool) {
        self.server.set_lockstep(on);
    }

    pub fn server(&self) -> &DataModel {
        self.server.server()
    }

    pub fn server_mut(&mut self) -> &mut DataModel {
        self.server.server_mut()
    }

    pub fn clients(&self) -> impl Iterator<Item = &DataModel> {
        self.clients.iter().map(ClientHost::client)
    }

    pub fn client(&self, index: usize) -> Option<&DataModel> {
        self.clients.get(index).map(ClientHost::client)
    }

    #[cfg(test)]
    pub(crate) fn client_host_mut(&mut self, index: usize) -> &mut ClientHost {
        &mut self.clients[index]
    }

    pub fn client_mut(&mut self, index: usize) -> Option<&mut DataModel> {
        self.clients.get_mut(index).map(ClientHost::client_mut)
    }

    /// A player joins (see [`ServerHost::join`]); a new client DataModel
    /// receives the replicated game, its PlayerScripts (from
    /// StarterPlayerScripts), and starts its LocalScripts. Returns the
    /// client's index.
    pub fn join(&mut self, name: &str, user_id: i64) -> Result<usize, EngineError> {
        self.join_with(name, user_id, &[])
    }

    /// [`Session::join`], with the input devices `present` when the client
    /// starts (see [`ClientHost::new`]).
    pub fn join_with(
        &mut self,
        name: &str,
        user_id: i64,
        present: &[crate::InputEvent],
    ) -> Result<usize, EngineError> {
        let (index, joined) = self.server.join(name, user_id)?;
        self.clients
            .push(ClientHost::new(&joined, &self.options, present)?);
        Ok(index)
    }

    /// One frame: the server steps, its changes replicate to every client,
    /// then each client steps.
    pub fn step(&mut self) {
        if self.studio_test_result.is_none() {
            self.advance();
        }
    }

    fn advance(&mut self) {
        profiling::scope!("Session::step");
        self.server.step();
        self.route();
        self.replicate();
        for client in &mut self.clients {
            client.step();
        }
        self.route();
    }

    /// One server frame, its changes delivered to the clients without
    /// stepping them: with [`Session::step_clients_by`], clients drawn at
    /// their own rate, as `rook-player` runs them.
    pub fn step_server(&mut self) {
        if self.studio_test_result.is_some() {
            return;
        }
        self.server.step();
        self.route();
        self.replicate();
    }

    /// One frame of every client, `dt` seconds long.
    pub fn step_clients_by(&mut self, dt: f64) {
        if self.studio_test_result.is_some() {
            return;
        }
        for client in &mut self.clients {
            client.step_by(dt);
        }
        self.route();
    }

    fn replicate(&mut self) {
        #[cfg(not(feature = "multi-client-testing"))]
        for (index, msg) in self.server.updates() {
            self.clients[index].deliver(&msg);
        }
        #[cfg(feature = "multi-client-testing")]
        {
            let mut shared = rook_dom::SharedProperties::default();
            let multiple = self.clients.len() > 1;
            self.server.send_updates(|index, msg| {
                self.clients[index].deliver_shared(&msg, multiple.then_some(&mut shared));
            });
        }
    }

    /// Deliver queued remote calls in both directions. Messages arrive in
    /// the order they were sent; each crosses within the same session frame
    /// (Approximation: Roblox delivers on the next network tick).
    fn route(&mut self) {
        profiling::scope!("Session::route");
        #[cfg(not(feature = "multi-client-testing"))]
        for (index, msg) in self.server.outgoing() {
            self.clients[index].deliver(&msg);
        }
        #[cfg(feature = "multi-client-testing")]
        {
            let mut shared = rook_dom::SharedProperties::default();
            let multiple = self.clients.len() > 1;
            self.server.send_outgoing(|index, msg| {
                self.clients[index].deliver_shared(&msg, multiple.then_some(&mut shared));
            });
        }
        for index in 0..self.clients.len() {
            for msg in self.clients[index].outgoing() {
                self.server.deliver(index, msg);
            }
        }
        if self.studio_test {
            self.serve_studio_test();
        }
    }

    fn serve_studio_test(&mut self) {
        for request in self.server.server().runtime().take_studio_test_requests() {
            match request {
                StudioTestRequest::AddPlayers(count) => {
                    for _ in 0..count {
                        self.add_test_player();
                    }
                }
                StudioTestRequest::EndTest(value) => {
                    self.studio_test_result.get_or_insert(value);
                }
                StudioTestRequest::LeaveTest => {}
            }
        }
        for index in 0..self.clients.len() {
            let asked = self.clients[index]
                .client()
                .runtime()
                .take_studio_test_requests();
            if asked.contains(&StudioTestRequest::LeaveTest) {
                self.leave(index);
            }
        }
    }

    fn add_test_player(&mut self) {
        let number = self.clients.len() + 1;
        if let Err(e) = self.join(&format!("Player{number}"), -(number as i64)) {
            tracing::warn!("studio test: adding a player failed: {e}");
        }
    }

    /// Run frames until `seconds` of server time have passed.
    pub fn run_for(&mut self, seconds: f64) {
        let target = self.server().now() + seconds;
        while self.studio_test_result.is_none() && self.server().now() + 1e-9 < target {
            self.step();
        }
    }

    pub fn input(&mut self, index: usize, event: crate::InputEvent) {
        let Some(client) = self.clients.get_mut(index) else {
            return;
        };
        for msg in client.input(event) {
            self.server.deliver(index, msg);
        }
    }

    pub fn player(&self, index: usize) -> Option<InstanceId> {
        self.server.player(index)
    }

    /// Whether client `index` is still connected.
    pub fn is_connected(&self, index: usize) -> bool {
        self.clients
            .get(index)
            .is_some_and(ClientHost::is_connected)
            && self.server.is_connected(index)
    }

    /// Why client `index` was disconnected and the notice it was given, if
    /// it has disconnected.
    pub fn disconnect_notice(&self, index: usize) -> Option<&crate::session::host::Disconnect> {
        self.clients
            .get(index)
            .and_then(ClientHost::disconnect_notice)
    }

    /// Disconnect client `index` as a lost connection (reason `Unknown`):
    /// its player and character are removed and every client hears
    /// `PlayerRemoving`. Returns false if it wasn't connected.
    pub fn leave(&mut self, index: usize) -> bool {
        let Some(player) = self.server.player(index) else {
            return false;
        };
        self.server.leave(player)
    }

    /// Server-side kick of client `index`, as `Player:Kick(message)`: the
    /// client is told with reason `CreatorKick` and the message (unless over
    /// 500 bytes). Returns false if it wasn't connected.
    pub fn kick(&mut self, index: usize, message: Option<&str>) -> bool {
        let Some(player) = self.server.player(index) else {
            return false;
        };
        self.server.kick(player, message)
    }

    pub fn close(&mut self, reason: CloseReason) -> usize {
        self.server.begin_close(reason, self.options.close_timeout);
        self.route();
        while self.server.waits_to_close() {
            self.advance();
        }
        self.advance();
        for client in &self.clients {
            client.client().fire_close();
        }
        self.server.finish_close()
    }
}
