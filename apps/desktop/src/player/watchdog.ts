type Progress = { time: number; frames?: number };

// MediaStream clocks can keep ticking after the last decoded picture.
export class PlaybackWatchdog {
  private previous?: Progress;
  private lastProgress = 0;

  stalled(current: Progress, now: number): boolean {
    const moved = !this.previous || (current.frames !== undefined && this.previous.frames !== undefined
      ? current.frames !== this.previous.frames
      : current.time !== this.previous.time);
    if (moved) this.lastProgress = now;
    this.previous = current;
    return now - this.lastProgress >= 12000;
  }
}
