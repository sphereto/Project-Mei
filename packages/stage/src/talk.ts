// Hold-to-talk. Start and stop take a moment on the native side, so they are chained: a quick tap can never
// send "stop" before "start" has finished.

export class HoldToTalk {
  private held = false;
  private started: Promise<boolean> = Promise.resolve(false);
  private readonly actions: {
    start(): Promise<unknown>;
    stop(): Promise<string>;
    heard(text: string): void;
    failed(error: unknown): void;
  };

  constructor(actions: HoldToTalk["actions"]) {
    this.actions = actions;
  }

  press(): void {
    if (this.held) return;
    this.held = true;
    this.started = this.actions.start().then(
      () => true,
      (error: unknown) => {
        this.actions.failed(error);
        return false;
      },
    );
  }

  async release(): Promise<void> {
    if (!this.held) return;
    this.held = false;
    if (!(await this.started)) return;
    try {
      const text = await this.actions.stop();
      if (text !== "") this.actions.heard(text);
    } catch (error) {
      this.actions.failed(error);
    }
  }
}
