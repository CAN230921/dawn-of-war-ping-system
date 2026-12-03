export interface Point {
  x: number;
  y: number;
}

export type Quad = [Point, Point, Point, Point];

export type RoomEvent =
  | { type: 'ping'; point: Point; sender?: string; color?: string }
  | { type: 'disconnected'; error: string | null };

export type ConnectionStatus = 'idle' | 'connecting' | 'connected' | 'error';

export type PingSource = 'self' | 'ally';

/** 用户选择的线路模式：auto=自动(国内阿里云/海外CF)、aliyun=强制阿里云、cloudflare=强制CF */
export type RouteMode = 'auto' | 'aliyun' | 'cloudflare';

/** 后端 join_room 实际返回连上的线路 */
export type ActiveRelayRoute = 'aliyun' | 'cloudflare' | 'custom';

export interface ActivePing {
  id: string;
  mapPoint: Point;
  minimapPoint: Point;
  source: PingSource;
  createdAt: number;
  color: string;
  label: string;
}

export interface CalibrationConfig {
  presetName: string;
  screenWidth: number;
  screenHeight: number;
  viewport: Quad;
  minimap: Quad;
  footprint: Quad;
  footprintValid: boolean;
}

export interface ProfileSettings {
  callsign: string;
  selfColor: string;
  routeMode: RouteMode;
  aliyunUrl: string;
  cloudflareUrl: string;
  invite: string;
  soundEnabled: boolean;
  pingDurationMs: number;
  calibration: CalibrationConfig;
}

export interface OverlaySyncPayload {
  calibration: CalibrationConfig;
  selfColor: string;
  callsign: string;
  pingDurationMs: number;
  connected: boolean;
  activeRoute: ActiveRelayRoute | null;
}
