import assert from 'node:assert/strict';
import { randomBytes } from 'node:crypto';
import { once } from 'node:events';
import { request as httpRequest } from 'node:http';
import { request as httpsRequest } from 'node:https';
import { setTimeout as delay } from 'node:timers/promises';
import { test } from 'node:test';

const base = new URL(process.env.RELAY_URL ?? 'http://127.0.0.1:8787');
const roomUrl = new URL('/v1/room', base);
const socketUrl = new URL(roomUrl);
socketUrl.protocol = roomUrl.protocol === 'https:' ? 'wss:' : 'ws:';
const firstPing = JSON.stringify({ v: 1, event: 'ping', x: 0, y: 1 });
const secondPing = JSON.stringify({ v: 1, event: 'ping', x: 0.64, y: 0.22, sender: '火力小队', color: '#38bdf8' });

const inviteCode = () => randomBytes(16).toString('hex');
const roomHeaders = (invite) => ({ Authorization: `Bearer ${invite}` });
async function nextEvent(socket, name) {
  try {
    return await once(socket, name, { signal: AbortSignal.timeout(10000) });
  } catch (error) {
    throw new Error(`WebSocket ${name} event was not received`, { cause: error });
  }
}

async function join(t, invite, extraHeaders = {}) {
  const socket = new WebSocket(socketUrl, { headers: { ...roomHeaders(invite), ...extraHeaders } });
  t.after(() => socket.close());
  await nextEvent(socket, 'open');
  return socket;
}

function rejectedUpgrade(invite) {
  return new Promise((resolve, reject) => {
    const request = roomUrl.protocol === 'https:' ? httpsRequest : httpRequest;
    const req = request(roomUrl, {
      headers: {
        ...roomHeaders(invite),
        Upgrade: 'websocket',
        Connection: 'Upgrade',
        'Sec-WebSocket-Version': '13',
        'Sec-WebSocket-Key': randomBytes(16).toString('base64'),
      },
      signal: AbortSignal.timeout(5000),
    }, (res) => {
      res.resume();
      resolve(res.statusCode);
    });
    req.on('upgrade', (_response, socket) => {
      socket.destroy();
      reject(new Error('Upgrade unexpectedly succeeded'));
    });
    req.on('error', reject);
    req.end();
  });
}

test('HTTP health, route, and upgrade validation', async () => {
  const health = await fetch(new URL('/healthz', base));
  assert.equal(health.status, 200);
  assert.equal(await health.text(), 'ok');
  assert.equal((await fetch(new URL('/unknown', base))).status, 404);
  const wrongMethod = await fetch(roomUrl, { method: 'POST' });
  assert.equal(wrongMethod.status, 405);
  assert.equal(wrongMethod.headers.get('Allow'), 'GET');
  assert.equal(await rejectedUpgrade('invalid'), 401);
  const invite = inviteCode();
  const noUpgrade = await fetch(roomUrl, { headers: roomHeaders(invite) });
  assert.equal(noUpgrade.status, 426);
  assert.equal(await noUpgrade.text(), 'WebSocket required');
});

test('bidirectional relay, sender and room isolation, rate limiting, and no replay', async (t) => {
  const invite = inviteCode();
  const sender = await join(t, invite);
  const teammate = await join(t, invite);
  const otherRoom = await join(t, inviteCode());
  const otherMessages = [];
  const received = [];
  const senderMessages = [];
  otherRoom.addEventListener('message', ({ data }) => otherMessages.push(data));
  teammate.addEventListener('message', ({ data }) => received.push(data));
  sender.addEventListener('message', ({ data }) => senderMessages.push(data));

  const delivered = nextEvent(teammate, 'message');
  sender.send(firstPing);
  sender.send(secondPing);
  assert.equal((await delivered)[0].data, firstPing);
  await delay(250);
  assert.deepEqual(received, [firstPing]);
  assert.deepEqual(senderMessages, []);
  assert.deepEqual(otherMessages, []);

  const newTeammate = await join(t, invite);
  const replyToSender = nextEvent(sender, 'message');
  const replyToNew = nextEvent(newTeammate, 'message');
  teammate.send(secondPing);
  const [[senderReply], [newReply]] = await Promise.all([replyToSender, replyToNew]);
  assert.equal(senderReply.data, secondPing);
  assert.equal(newReply.data, secondPing);
  await delay(100);
  assert.deepEqual(received, [firstPing]);
  assert.deepEqual(otherMessages, []);
});

test('rooms ignore legacy map hints and still enforce six-player capacity', async (t) => {
  const invite = inviteCode();
  const members = [
    await join(t, invite, { 'X-Map-Id': 'old_map-a' }),
    await join(t, invite, { 'X-Map-Id': 'old_map-b' }),
  ];
  for (let index = members.length; index < 6; index++) {
    members.push(await join(t, invite));
  }
  const delivered = nextEvent(members[1], 'message');
  members[0].send(firstPing);
  assert.equal((await delivered)[0].data, firstPing);
  assert.equal(await rejectedUpgrade(invite), 409);
  const departures = members.map(async (member) => {
    const closed = nextEvent(member, 'close');
    member.close(1000);
    assert.equal((await closed)[0].code, 1000);
  });
  await Promise.all(departures);
  await join(t, invite);
});

test('rejects unsupported, oversized, and invalid messages with a close code', async (t) => {
  const cases = [
    [new Uint8Array([1]), 1003],
    [' '.repeat(1025), 1009],
    ['{', 1008],
    [JSON.stringify({ v: 1, event: 'ping', x: 1.01, y: 0 }), 1008],
    [JSON.stringify({ v: 2, event: 'ping', x: 0, y: 0 }), 1008],
    [JSON.stringify({ v: 1, event: 'other', x: 0, y: 0 }), 1008],
    [JSON.stringify({ v: 1, event: 'ping', x: 0, y: 0, extra: true }), 1008],
    [JSON.stringify({ v: 1, event: 'ping', x: 0, y: 0, sender: '甲'.repeat(17) }), 1008],
    [JSON.stringify({ v: 1, event: 'ping', x: 0, y: 0, sender: 'a\nb' }), 1008],
    [JSON.stringify({ v: 1, event: 'ping', x: 0, y: 0, color: '#ff990' }), 1008],
  ];
  for (const [payload, expectedCode] of cases) {
    const socket = await join(t, inviteCode());
    const closed = nextEvent(socket, 'close');
    socket.send(payload);
    assert.equal((await closed)[0].code, expectedCode);
  }
});
