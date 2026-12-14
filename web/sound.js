// Plays what the worker mixed. It sends blocks of frames, left and right interleaved, a game step at a time;
// the sound device asks for 128 frames at a time on its own clock. The queue between them is kept short,
// so a sound is heard with the frame that caused it.
const START = 2400; // Frames queued before playing (50 ms at 48 kHz): room for a frame that comes late.
const MOST = 9600; // More than this waiting (200 ms) means the game ran ahead of the device: the oldest is dropped.
class GameSound extends AudioWorkletProcessor {
  constructor() {
    super();
    this.blocks = [];
    this.at = 0;
    this.queued = 0;
    this.playing = false;
    // For the page's report: frames played, frames dropped, times the queue ran dry (and how many frames
    // had played by each), and the loudest sample played.
    this.told = { played: 0, dropped: 0, dry: 0, peak: 0, dryAt: [] };
    this.port.onmessage = ({ data }) => {
      if (data === 'report') {
        this.port.postMessage({ ...this.told, queued: this.queued });
        return;
      }
      this.blocks.push(data);
      this.queued += data.length / 2;
      while (this.queued > MOST && this.blocks.length > 1) {
        const gone = (this.blocks.shift().length - this.at) / 2;
        this.at = 0;
        this.queued -= gone;
        this.told.dropped += gone;
      }
    };
  }
  process(_inputs, outputs) {
    const [left, right] = outputs[0];
    if (!this.playing) {
      if (this.queued < START) return true;
      this.playing = true;
    }
    for (let i = 0; i < left.length; i++) {
      const block = this.blocks[0];
      // Ran dry: silence until enough is queued again.
      if (!block) {
        this.playing = false;
        this.told.dry++;
        if (this.told.dryAt.length < 20) this.told.dryAt.push(this.told.played);
        break;
      }
      const l = block[this.at],
        r = block[this.at + 1];
      left[i] = l;
      if (right) right[i] = r;
      this.told.peak = Math.max(this.told.peak, Math.abs(l), Math.abs(r));
      this.at += 2;
      this.queued--;
      this.told.played++;
      if (this.at >= block.length) {
        this.blocks.shift();
        this.at = 0;
      }
    }
    return true;
  }
}
registerProcessor('game-sound', GameSound);
