/** A port nobody listens on. A fixed one may be serving another checkout's build, and a check of that would pass for this one. */
import { createServer } from 'node:net';

export const freePort = () => new Promise((done, no) => {
  const s = createServer().once('error', no).listen(0, '127.0.0.1', () => { const { port } = s.address(); s.close(() => done(port)); });
});
