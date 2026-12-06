import { test } from 'node:test';
import assert from 'node:assert/strict';
import { follower, NEAR } from './follow.ts';

// A scroll box like the browser's: scrollTop is clamped to the content.
function box(height = 1000, view = 400) {
  let top = 0;
  return {
    clientHeight: view,
    scrollHeight: height,
    get scrollTop() { return top; },
    set scrollTop(v: number) { top = Math.max(0, Math.min(v, this.scrollHeight - this.clientHeight)); },
  };
}

test('follows streamed content while at the end', () => {
  const b = box();
  const f = follower(b);
  f.jump();
  assert.equal(b.scrollTop, 600);
  b.scrollHeight = 1300; // a delta arrived
  f.grew();
  assert.equal(b.scrollTop, 900);
  f.scrolled(); // the programmatic move fires a scroll event; it must not stop following
  assert.ok(f.following);
});

test('scrolling up during a stream keeps the reading position', () => {
  const b = box();
  const shown: boolean[] = [];
  const f = follower(b, (_, away) => shown.push(away));
  f.jump();
  b.scrollTop = 300; // the person scrolls up
  f.scrolled();
  assert.equal(f.following, false);
  for (let h = 1100; h <= 3000; h += 100) { b.scrollHeight = h; f.grew(); }
  assert.equal(b.scrollTop, 300, 'never pulled back down');
  assert.equal(shown.at(-1), true, 'jump control shown');
});

test('a small upward nudge inside the threshold still stops following', () => {
  const b = box();
  const f = follower(b);
  f.jump();
  b.scrollTop = 600 - (NEAR - 10);
  f.scrolled();
  assert.equal(f.following, false);
  b.scrollHeight = 1200;
  f.grew();
  assert.equal(b.scrollTop, 570);
});

test('upward wheel intent stops following before the scroll event lands', () => {
  const b = box();
  const f = follower(b);
  f.jump();
  f.release();
  b.scrollHeight = 1500;
  f.grew();
  assert.equal(b.scrollTop, 600);
});

test('scrolling back near the end resumes following and hides the control', () => {
  const b = box();
  let away = true;
  const f = follower(b, (_, a) => (away = a));
  f.jump();
  b.scrollTop = 100; f.scrolled();
  b.scrollTop = 600 - 20; f.scrolled(); // moving down, within NEAR
  assert.ok(f.following);
  assert.equal(away, false);
  b.scrollHeight = 1400; f.grew();
  assert.equal(b.scrollTop, 1000);
});

test('content shrinking while at the end keeps following', () => {
  const b = box(2000);
  const f = follower(b);
  f.jump();
  b.scrollHeight = 1500; b.scrollTop = b.scrollTop; // the browser clamps
  f.scrolled();
  assert.ok(f.following);
});

test('jump() always returns to the newest line, for a new message or the control', () => {
  const b = box();
  const f = follower(b);
  b.scrollTop = 0; f.scrolled(); f.release();
  f.jump();
  assert.ok(f.following);
  assert.equal(b.scrollTop, 600);
});

test('a short reply that fits the view never shows the control', () => {
  const b = box(300, 400);
  let away = false;
  const f = follower(b, (_, a) => (away = a));
  f.release();
  f.grew();
  assert.equal(away, false);
});
