export class FakeWebSocket {
  static readonly OPEN = 1;
  static instances: FakeWebSocket[] = [];

  static get last(): FakeWebSocket | undefined {
    return FakeWebSocket.instances.at(-1);
  }

  static reset(): void {
    FakeWebSocket.instances = [];
  }

  readonly url: string;
  readyState = 0;
  binaryType: BinaryType = "blob";
  closed = false;
  sent: unknown[] = [];
  onopen: ((event: Event) => void) | null = null;
  onmessage: ((event: MessageEvent) => void) | null = null;
  onclose: ((event: CloseEvent) => void) | null = null;
  onerror: ((event: Event) => void) | null = null;

  constructor(url: string) {
    this.url = url;
    FakeWebSocket.instances.push(this);
  }

  open(): void {
    this.readyState = FakeWebSocket.OPEN;
    this.onopen?.(new Event("open"));
  }

  send(data: unknown): void {
    this.sent.push(data);
  }

  sentJson<T = unknown>(): T[] {
    return this.sent.map((entry) => JSON.parse(String(entry)) as T);
  }

  receive(data: string | ArrayBuffer): void {
    this.onmessage?.({ data } as MessageEvent);
  }

  receiveJson(frame: unknown): void {
    this.receive(JSON.stringify(frame));
  }

  close(): void {
    this.closed = true;
    this.readyState = 3;
  }

  closeFromServer(code = 1006, reason = ""): void {
    this.readyState = 3;
    this.onclose?.({ code, reason } as CloseEvent);
  }

  fail(): void {
    this.onerror?.(new Event("error"));
  }
}
