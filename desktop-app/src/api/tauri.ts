import { Channel, invoke, isTauri } from '@tauri-apps/api/core';
import { emit, listen, type UnlistenFn } from '@tauri-apps/api/event';
import type {
  ActivePing,
  ActiveRelayRoute,
  OverlaySyncPayload,
  Point,
  Quad,
  RoomEvent,
} from '../types';

export const IN_TAURI = isTauri();

export const OVERLAY_EVENT_PING = 'dow4:overlay-ping';
export const OVERLAY_EVENT_SYNC = 'dow4:overlay-sync';

/** ---------- 本地浏览器预览降级用的单应性投影 ---------- */
const EPSILON = 1e-10;

interface Homography {
  origin: Point;
  scale: number;
  a: number;
  b: number;
  d: number;
  e: number;
  g: number;
  h: number;
}

function diff(a: Point, b: Point): Point {
  return { x: a.x - b.x, y: a.y - b.y };
}
function scalePt(p: Point, s: number): Point {
  return { x: p.x * s, y: p.y * s };
}
function cross(a: Point, b: Point): number {
  return a.x * b.y - a.y * b.x;
}
function isFinitePt(p: Point): boolean {
  return Number.isFinite(p.x) && Number.isFinite(p.y);
}

function createProjection(corners: Quad): Homography | null {
  const origin = corners[0];
  const relative = corners.map((pt) => diff(pt, origin));
  let scale = 0;
  for (const pt of relative) {
    scale = Math.max(scale, Math.abs(pt.x), Math.abs(pt.y));
  }
  if (!Number.isFinite(scale) || scale <= 0 || !corners.every(isFinitePt)) return null;
  const points = relative.map((pt) => scalePt(pt, 1 / scale));
  const edges = [0, 1, 2, 3].map((i) => diff(points[(i + 1) % 4], points[i]));
  const winding = Math.sign(cross(edges[0], edges[1]));
  for (let i = 0; i < 4; i++) {
    if (cross(edges[i], edges[(i + 1) % 4]) * winding <= EPSILON) return null;
  }
  const [p0, p1, p2, p3] = points;
  const first = diff(p1, p2);
  const second = diff(p3, p2);
  const delta = diff(diff(p0, p1), diff(p3, p2));
  const determinant = cross(first, second);
  if (!Number.isFinite(determinant) || Math.abs(determinant) <= EPSILON) return null;
  const g = cross(delta, second) / determinant;
  const h = cross(first, delta) / determinant;
  return {
    origin,
    scale,
    a: (1 + g) * p1.x,
    b: (1 + h) * p3.x,
    d: (1 + g) * p1.y,
    e: (1 + h) * p3.y,
    g,
    h,
  };
}

function toUnit(proj: Homography, input: Point): Point | null {
  const pt = scalePt(diff(input, proj.origin), 1 / proj.scale);
  const u = { x: proj.a - pt.x * proj.g, y: proj.d - pt.y * proj.g };
  const v = { x: proj.b - pt.x * proj.h, y: proj.e - pt.y * proj.h };
  const det = cross(u, v);
  if (!Number.isFinite(det) || Math.abs(det) <= EPSILON) return null;
  const x = cross(pt, v) / det;
  const y = cross(u, pt) / det;
  if (x < -EPSILON || x > 1 + EPSILON || y < -EPSILON || y > 1 + EPSILON) return null;
  return { x: Math.min(1, Math.max(0, x)), y: Math.min(1, Math.max(0, y)) };
}

function toQuad(proj: Homography, pt: Point): Point | null {
  const w = 1 + proj.g * pt.x + proj.h * pt.y;
  if (Math.abs(w) <= EPSILON) return null;
  const out = {
    x: proj.origin.x + (proj.scale * (proj.a * pt.x + proj.b * pt.y)) / w,
    y: proj.origin.y + (proj.scale * (proj.d * pt.x + proj.e * pt.y)) / w,
  };
  return isFinitePt(out) ? out : null;
}

/** ---------- 严格对齐最新 desktop-backend/src/tauri_api.rs ---------- */

export async function makeRoomInvite(): Promise<string> {
  if (IN_TAURI) {
    return invoke<string>('make_room_invite');
  }
  const bytes = new Uint8Array(16);
  crypto.getRandomValues(bytes);
  return Array.from(bytes, (b) => b.toString(16).padStart(2, '0')).join('');
}

let mockHandler: ((event: RoomEvent) => void) | null = null;

export async function joinRoom(params: {
  relayOrigin: string;
  invite: string;
  automatic: boolean;
  onEvent: (event: RoomEvent) => void;
}): Promise<ActiveRelayRoute> {
  if (IN_TAURI) {
    const events = new Channel<RoomEvent>();
    events.onmessage = params.onEvent;
    return invoke<ActiveRelayRoute>('join_room', {
      relayOrigin: params.relayOrigin,
      invite: params.invite,
      events,
      automatic: params.automatic,
    });
  }

  if (!/^[0-9a-f]{32}$/.test(params.invite)) {
    throw new Error('邀请码必须是 32 位小写十六进制字符');
  }
  mockHandler = params.onEvent;
  if (params.relayOrigin.includes('canserve.top')) return 'aliyun';
  if (params.relayOrigin.includes('workers.dev')) {
    return params.automatic ? 'aliyun' : 'cloudflare';
  }
  return 'custom';
}

export async function leaveRoom(): Promise<void> {
  if (IN_TAURI) {
    await invoke('leave_room');
    return;
  }
  mockHandler = null;
}

export async function sendRoomPing(params: {
  point: Point;
  sender?: string;
  color?: string;
}): Promise<void> {
  if (IN_TAURI) {
    await invoke('send_room_ping', {
      point: params.point,
      sender: params.sender ?? null,
      color: params.color ?? null,
    });
    return;
  }
  // Web 预览模式：0.45 秒后模拟队友带呼号与颜色回传标点
  if (mockHandler) {
    const handler = mockHandler;
    setTimeout(() => {
      handler({
        type: 'ping',
        point: {
          x: Math.min(0.96, Math.max(0.04, params.point.x + (Math.random() - 0.5) * 0.08)),
          y: Math.min(0.96, Math.max(0.04, params.point.y + (Math.random() - 0.5) * 0.08)),
        },
        sender: '星际战士2号',
        color: '#38bdf8',
      });
    }, 450);
  }
}

export async function projectViewportClick(params: {
  position: Point;
  viewport: Quad;
  footprint: Quad;
  minimap: Quad;
}): Promise<Point | null> {
  if (IN_TAURI) {
    return invoke<Point | null>('project_viewport_click', params);
  }
  const vpProj = createProjection(params.viewport);
  const fpProj = createProjection(params.footprint);
  const mmProj = createProjection(params.minimap);
  if (!vpProj || !fpProj || !mmProj) return null;
  const unit = toUnit(vpProj, params.position);
  if (!unit) return null;
  const pixel = toQuad(fpProj, unit);
  if (!pixel) return null;
  return toUnit(mmProj, pixel);
}

export async function projectMinimapClick(params: {
  position: Point;
  minimap: Quad;
}): Promise<Point | null> {
  if (IN_TAURI) {
    return invoke<Point | null>('project_minimap_click', params);
  }
  const mmProj = createProjection(params.minimap);
  if (!mmProj) return null;
  return toUnit(mmProj, params.position);
}

export async function placeMinimapPing(params: {
  point: Point;
  minimap: Quad;
}): Promise<Point | null> {
  if (IN_TAURI) {
    return invoke<Point | null>('place_minimap_ping', params);
  }
  if (params.point.x < 0 || params.point.x > 1 || params.point.y < 0 || params.point.y > 1) {
    return null;
  }
  const mmProj = createProjection(params.minimap);
  if (!mmProj) return null;
  return toQuad(mmProj, params.point);
}

export async function openOverlayWindow(): Promise<void> {
  if (!IN_TAURI) return;
  await invoke('open_overlay_window');
}

export async function closeOverlayWindow(): Promise<void> {
  if (!IN_TAURI) return;
  await invoke('close_overlay_window');
}

export async function setOverlayClickThrough(ignore: boolean): Promise<void> {
  if (!IN_TAURI) return;
  await invoke('set_overlay_click_through', { ignore });
}

export async function emitOverlayPing(ping: ActivePing): Promise<void> {
  if (!IN_TAURI) return;
  await emit(OVERLAY_EVENT_PING, ping);
}

export async function emitOverlaySync(payload: OverlaySyncPayload): Promise<void> {
  if (!IN_TAURI) return;
  await emit(OVERLAY_EVENT_SYNC, payload);
}

export async function listenOverlayPing(cb: (ping: ActivePing) => void): Promise<UnlistenFn> {
  if (!IN_TAURI) return () => {};
  return listen<ActivePing>(OVERLAY_EVENT_PING, (e) => cb(e.payload));
}

export async function listenOverlaySync(
  cb: (payload: OverlaySyncPayload) => void,
): Promise<UnlistenFn> {
  if (!IN_TAURI) return () => {};
  return listen<OverlaySyncPayload>(OVERLAY_EVENT_SYNC, (e) => cb(e.payload));
}
