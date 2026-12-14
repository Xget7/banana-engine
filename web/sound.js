// Plays what the worker mixed. It sends blocks of frames, left and right interleaved, a game step at a time;
// the sound device asks for 128 frames at a time on its own clock. The queue between them is kept short,
// so a sound is heard with the frame that caused it.
// The two clocks part: a device may pause after it starts (one on Linux stopped for 200 ms) and its clock runs
// a little fast or slow against the game's. So the speaker reads the queue a little faster while more than START
// waits, and a little slower while less does: the queue returns to START without a gap or a lost frame, at a
// pitch at most a third of a semitone off while it does.
const START = 2400; // Frames queued before playing (50 ms at 48 kHz): room for a frame that comes late.
const MOST = 24000; // More than this waiting (500 ms) means the game ran far ahead of the device: the oldest is dropped.
const FASTEST = 1.02; // Frames read per frame played, at most and at least.
const SLOWEST = 0.99;
const GAIN = 0.02; // How much faster per START of excess: 2% faster with 50 ms too many waiting.
const SMOOTH = 128 / (0.25 * 48000); // The queue's level is followed over a quarter second, so no single block moves the pitch.
const SIZE = 32768; // Frames the ring holds: MOST and the largest block (4 steps of 800) fit.
class GameSound extends AudioWorkletProcessor {
  constructor() {
    super();
    this.ring = new Float32Array(SIZE * 2);
    this.read = 0; // the ring's oldest frame
    this.queued = 0;
    this.frac = 0; // how far past `read` the next frame played lies, from 0 to 1
    this.level = 0; // the queue's length, followed slowly
    this.playing = false;
    // For the page's report: frames of the game's played, frames dropped, times the queue ran dry (and how many
    // frames had played by each), the loudest sample played, and the fastest and slowest it read.
    this.told = { played: 0, dropped: 0, dry: 0, peak: 0, dryAt: [], fastest: 1, slowest: 1 };
    this.port.onmessage = ({ data }) => {
      if (data === 'report') {
        this.port.postMessage({ ...this.told, queued: this.queued });
        return;
      }
      const frames = data.length / 2;
      const at = ((this.read + this.queued) % SIZE) * 2;
      const first = Math.min(frames * 2, SIZE * 2 - at);
      this.ring.set(data.subarray(0, first), at);
      this.ring.set(data.subarray(first), 0);
      this.queued += frames;
      if (this.queued > MOST) {
        const gone = this.queued - MOST;
        this.read = (this.read + gone) % SIZE;
        this.queued = MOST;
        this.told.dropped += gone;
      }
    };
  }
  process(_inputs, outputs) {
    const [left, right] = outputs[0];
    if (!this.playing) {
      if (this.queued < START) return true;
      this.playing = true;
      this.level = this.queued;
    }
    this.level += (this.queued - this.level) * SMOOTH;
    const rate = Math.min(FASTEST, Math.max(SLOWEST, 1 + ((this.level - START) / START) * GAIN));
    this.told.fastest = Math.max(this.told.fastest, rate);
    this.told.slowest = Math.min(this.told.slowest, rate);
    const ring = this.ring;
    for (let i = 0; i < left.length; i++) {
      // Ran dry: silence until enough is queued again.
      if (!this.queued) {
        this.playing = false;
        this.frac = 0;
        this.told.dry++;
        if (this.told.dryAt.length < 20) this.told.dryAt.push(this.told.played);
        break;
      }
      // Between the oldest frame and the next, as far as `frac`; the last frame waiting is played as it is.
      const a = this.read * 2,
        b = this.queued > 1 ? ((this.read + 1) % SIZE) * 2 : a,
        f = this.frac;
      const l = ring[a] + (ring[b] - ring[a]) * f,
        r = ring[a + 1] + (ring[b + 1] - ring[a + 1]) * f;
      left[i] = l;
      if (right) right[i] = r;
      this.told.peak = Math.max(this.told.peak, Math.abs(l), Math.abs(r));
      this.frac += rate;
      const whole = Math.min(this.queued, Math.floor(this.frac));
      this.frac -= Math.floor(this.frac);
      this.read = (this.read + whole) % SIZE;
      this.queued -= whole;
      this.told.played += whole;
    }
    return true;
  }
}
registerProcessor('game-sound', GameSound);
