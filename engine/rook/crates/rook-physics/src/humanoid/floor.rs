use super::controllers::speed_in;
use super::*;

const RESTING_SINK: f32 = 0.05;

impl Physics {
    pub(super) fn sense_floor(
        &self,
        c: &Controller,
        body: RigidBodyHandle,
        root: &CFrame,
    ) -> Option<Floor> {
        let drive = &c.drive;
        let half = drive.root_size * 0.5;
        // Getting up or leaving a sit, the root stands up where it lay, its
        // bottom at or under the floor, and has to feel that floor to rise
        // off it.
        let start = if c.state == State::GettingUp || c.rising {
            0.0
        } else if drive.standing_height >= half.y {
            half.y - RESTING_SINK
        } else {
            half.y
        };
        let foot = Footprint {
            frame: *root,
            half,
            start,
            length: drive.standing_height - start + states::reach(drive),
        };
        self.floor_under(Feeler::Body(body), &foot)
    }
}

impl Physics {
    pub fn floor_under_moved_root(
        &mut self,
        dom: &mut Dom,
        root: InstanceId,
    ) -> Option<(InstanceId, Option<u32>)> {
        let humanoid = *self
            .controllers
            .iter()
            .find(|(_, c)| c.drive.root == root && c.drive.evaluate)?
            .0;
        self.sync(dom);
        let c = self
            .controllers
            .get(&humanoid)
            .filter(|c| c.shows_floor())?;
        let r = self.rooted(root)?;
        let floor = self.sense_floor(c, r.body, &self.root_pose(&r));
        Some((
            humanoid,
            floor.map(|f| self.material_of(dom, f.collider, f.part)),
        ))
    }

    pub fn watch_bystanders(&mut self, bystanders: Vec<Bystander>) {
        self.watched = (self.bystanders.iter())
            .map(|b| (b.humanoid, b.state))
            .collect();
        self.bystanders = bystanders;
    }

    pub fn sense_edited_floors(&mut self, dom: &mut Dom, stepped: u64, reports: &mut [Report]) {
        if reports.iter().all(|r| r.floor_material.is_none()) {
            return;
        }
        self.sync(dom);
        if self.generation() == stepped {
            return;
        }
        for report in reports.iter_mut().filter(|r| r.floor_material.is_some()) {
            let Some(c) = self.controllers.get(&report.humanoid) else {
                continue;
            };
            let Some(r) = self.rooted(c.drive.root).filter(|_| c.drive.evaluate) else {
                continue;
            };
            report.floor_material = self
                .sense_floor(c, r.body, &self.root_pose(&r))
                .map(|f| self.material_of(dom, f.collider, f.part));
        }
    }

    fn footings(&self) -> impl Iterator<Item = (InstanceId, InstanceId)> {
        self.controllers.values().filter_map(|c| {
            let d = &c.drive;
            let floor = c.floor.filter(|_| c.state.grounded())?;
            let root = self.root_pose(&self.rooted(d.root)?).position.y;
            over(root, floor.y, d.standing_height, d.root_size.y).then_some((d.root, floor.part))
        })
    }

    pub(crate) fn supports(&self) -> impl Iterator<Item = InstanceId> {
        self.footings().map(|(_, floor)| floor)
    }

    pub(crate) fn stand_on_floors(&mut self) {
        let mine = self.footings();
        let theirs = self
            .bystanders
            .iter()
            .filter_map(|&b| Some((b.root, self.floor_of_remote(b)?.part)));
        let pairs: Vec<_> = mine.chain(theirs).collect();
        let parts = &self.parts;
        self.touch.stand(pairs, |p| parts.contains_key(&p));
    }

    pub fn bystanders_seen(&self, dom: &Dom) -> Vec<Seen> {
        self.bystanders
            .iter()
            .map(|&b| {
                let floor = self.floor_of_remote(b);
                let carried = floor.as_ref().map_or(glam::Vec3::ZERO, |f| f.velocity);
                let velocity = crate::assembly::part_velocity(dom, self, b.root);
                Seen {
                    humanoid: b.humanoid,
                    state: b.state,
                    floor_material: floor.map(|f| self.material_of(dom, f.collider, f.part)),
                    speed: speed_in(b.state, velocity, carried),
                }
            })
            .collect()
    }

    fn floor_of_remote(&self, of: Bystander) -> Option<Floor> {
        let body = self.body_of(of.root)?;
        let b = self.bodies.get(&body)?;
        if !b.remote || b.asm.anchored {
            return None;
        }
        let offset = b.asm.members.iter().find(|m| m.part == of.root)?.offset;
        let root = self.root_pose(&Rooted { body, offset });
        let half = of.root_size * 0.5;
        let start = half.y - RESTING_SINK;
        let reach = states::landing_reach(of.standing_height, of.root_size.y);
        let foot = Footprint {
            frame: root,
            half,
            start,
            length: of.standing_height - start + reach,
        };
        let floor = self.floor_under(Feeler::Body(body), &foot)?;
        over(root.position.y, floor.y, of.standing_height, of.root_size.y).then_some(floor)
    }
}

fn over(root: f32, floor: f32, standing_height: f32, root_height: f32) -> bool {
    let above = root - (floor + standing_height);
    -standing_height < above && above <= states::landing_reach(standing_height, root_height)
}
