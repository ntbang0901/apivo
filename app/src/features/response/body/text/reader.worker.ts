import { type Answer, createResponder, type Question } from './reader';

const answer = createResponder();

self.onmessage = ({ data }: MessageEvent<Question>) => {
  const reply: Answer = answer(data);
  self.postMessage(reply);
};
