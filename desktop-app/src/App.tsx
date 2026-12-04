import { useCallback, useEffect, useRef, useState } from 'react';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { ChevronDown, ChevronUp, Minus, Monitor, Square, X } from 'lucide-react';
import heroBg from './assets/hero-bg.jpg';
import {
  closeOverlayWindow,
  emitOverlayPing,
  emitOverlaySync,
  IN_TAURI,
  joinRoom,
  leaveRoom,
  makeRoomInvite,
  openOverlayWindow,
  placeMinimapPing,
  sendRoomPing,
} from './api/tauri';
import { createPresetCalibration } from './utils/calibration';
import { OverlayWindow } from './components/OverlayWindow';
import { RoomPanel } from './components/RoomPanel';
import type {
  ActivePing,
  ActiveRelayRoute,
  ConnectionStatus,
  Point,
  ProfileSettings,
} from './types';
import { playPingSound } from './utils/sound';

const STORAGE_KEY = 'dow4_ping_profile_v4';
const DEFAULT_ALIYUN_URL = 'wss://dow4-ping.canserve.top';
const DEFAULT_CF_URL = 'wss://dow4-team-ping-relay.dow4ping.workers.dev';

function loadSettings(): ProfileSettings {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (raw) {
      return JSON.parse(raw) as ProfileSettings;
    }
  } catch {
    // 忽略损坏缓存
  }
  return {
    callsign: '指挥官',
    selfColor: '#5ee8a8',
    routeMode: 'auto',
    aliyunUrl: DEFAULT_ALIYUN_URL,
    cloudflareUrl: DEFAULT_CF_URL,
    invite: '',
    soundEnabled: true,
    pingDurationMs: 4500,
    calibration: createPresetCalibration('1080p'),
  };
}

/** 帝国战术星盘准星 SVG 徽标 */
function ImperialReticleIcon() {
  return (
    <svg width="18" height="18" viewBox="0 0 24 24" fill="none" aria-hidden="true">
      <circle cx="12" cy="12" r="7.5" stroke="#d5a454" strokeWidth="1.2" />
      <circle cx="12" cy="12" r="2.2" fill="#f0c97a" />
      <line x1="12" y1="1.5" x2="12" y2="7" stroke="#d5a454" strokeWidth="1.2" />
      <line x1="12" y1="17" x2="12" y2="22.5" stroke="#d5a454" strokeWidth="1.2" />
      <line x1="1.5" y1="12" x2="7" y2="12" stroke="#d5a454" strokeWidth="1.2" />
      <line x1="17" y1="12" x2="22.5" y2="12" stroke="#d5a454" strokeWidth="1.2" />
    </svg>
  );
}

export function App() {
  const isOverlayMode = new URLSearchParams(window.location.search).get('mode') === 'overlay';
  if (isOverlayMode) {
    return <OverlayWindow />;
  }
  return <GothicCompanion />;
}

function GothicCompanion() {
  const [settings, setSettings] = useState<ProfileSettings>(loadSettings);
  const [status, setStatus] = useState<ConnectionStatus>('idle');
  const [activeRoute, setActiveRoute] = useState<ActiveRelayRoute | null>(null);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);
  const [overlayOpen, setOverlayOpen] = useState(false);
  const [overlayBusy, setOverlayBusy] = useState(false);
  const [showCalib, setShowCalib] = useState(false);

  const settingsRef = useRef(settings);
  settingsRef.current = settings;

  useEffect(() => {
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(settings));
    } catch {
      // 忽略存储限制
    }
  }, [settings]);

  useEffect(() => {
    if (!overlayOpen) return;
    void emitOverlaySync({
      calibration: settings.calibration,
      selfColor: settings.selfColor,
      callsign: settings.callsign,
      pingDurationMs: settings.pingDurationMs,
      connected: status === 'connected',
      activeRoute,
    });
  }, [overlayOpen, settings, status, activeRoute]);

  const updateSettings = useCallback((patch: Partial<ProfileSettings>) => {
    setSettings((prev) => ({ ...prev, ...patch }));
  }, []);

  const pushPingToOverlay = useCallback(
    async (
      mapPoint: Point,
      source: 'self' | 'ally',
      override?: { sender?: string; color?: string },
    ) => {
      const cur = settingsRef.current;
      const minimapPoint = await placeMinimapPing({
        point: mapPoint,
        minimap: cur.calibration.minimap,
      });
      if (!minimapPoint) return;

      const ping: ActivePing = {
        id: `${Date.now()}-${Math.random().toString(36).slice(2, 7)}`,
        mapPoint,
        minimapPoint,
        source,
        createdAt: Date.now(),
        color:
          source === 'self'
            ? cur.selfColor
            : override?.color && /^#[0-9a-fA-F]{6}$/.test(override.color)
              ? override.color
              : '#4ea6f7',
        label:
          source === 'self'
            ? cur.callsign.trim() || '己方'
            : override?.sender?.trim() || '队友',
      };
      if (cur.soundEnabled) {
        playPingSound(source);
      }
      await emitOverlayPing(ping);
    },
    [],
  );

  const handleCreateAndCopyInvite = async () => {
    try {
      setErrorMessage(null);
      const invite = await makeRoomInvite();
      updateSettings({ invite });
      try {
        await navigator.clipboard.writeText(invite);
      } catch {
        // 忽略剪贴板权限限制
      }
    } catch (err) {
      setErrorMessage(String(err));
    }
  };

  const handleJoin = async () => {
    const automatic = settings.routeMode === 'auto';
    const relayOrigin = (
      settings.routeMode === 'aliyun' ? settings.aliyunUrl : settings.cloudflareUrl
    ).trim();

    setErrorMessage(null);
    setStatus('connecting');
    try {
      const route = await joinRoom({
        relayOrigin,
        invite: settings.invite.trim(),
        automatic,
        onEvent: (event) => {
          if (event.type === 'ping') {
            void pushPingToOverlay(event.point, 'ally', {
              sender: event.sender,
              color: event.color,
            });
          } else if (event.type === 'disconnected') {
            setStatus(event.error ? 'error' : 'idle');
            setActiveRoute(null);
            if (event.error) {
              setErrorMessage(`连接断开：${event.error}`);
            }
          }
        },
      });
      setActiveRoute(route);
      setStatus('connected');
    } catch (err) {
      setStatus('error');
      setActiveRoute(null);
      setErrorMessage(String(err));
    }
  };

  const handleLeave = async () => {
    try {
      await leaveRoom();
    } finally {
      setStatus('idle');
      setActiveRoute(null);
      setErrorMessage(null);
    }
  };

  const handleToggleOverlay = async () => {
    if (overlayBusy) return;
    if (!IN_TAURI) {
      setOverlayOpen((v) => !v);
      return;
    }
    setOverlayBusy(true);
    setErrorMessage(null);
    try {
      if (overlayOpen) await closeOverlayWindow();
      else await openOverlayWindow();
      setOverlayOpen(!overlayOpen);
    } catch (err) {
      setErrorMessage(`悬浮窗切换失败：${String(err)}`);
    } finally {
      setOverlayBusy(false);
    }
  };

  const handleTestPing = async () => {
    const pt = { x: 0.5, y: 0.5 };
    await pushPingToOverlay(pt, 'self');
    if (status === 'connected') {
      try {
        await sendRoomPing({
          point: pt,
          sender: settings.callsign.trim() || undefined,
          color: settings.selfColor,
        });
      } catch (err) {
        setErrorMessage(`发送测试标点失败：${String(err)}`);
      }
    }
  };

  const handleWinAction = async (action: 'minimize' | 'maximize' | 'close') => {
    if (!IN_TAURI) return;
    const win = getCurrentWindow();
    if (action === 'minimize') await win.minimize();
    if (action === 'maximize') await win.toggleMaximize();
    if (action === 'close') await win.close();
  };

  const routeNameMap: Record<ActiveRelayRoute, string> = {
    aliyun: '阿里云',
    cloudflare: 'CF',
    custom: '自定义',
  };

  const statusText: Record<ConnectionStatus, string> = {
    idle: '未连接',
    connecting: '连接中...',
    connected: activeRoute ? `已连接 · ${routeNameMap[activeRoute]}` : '已连接',
    error: '连接异常',
  };

  const shortPresetLabel = settings.calibration.presetName.replace(' 标准', '');

  const presets: Array<{ key: '1080p' | '1440p' | '4k' | 'diamond'; label: string }> = [
    { key: '1080p', label: '1080p' },
    { key: '1440p', label: '2K' },
    { key: '4k', label: '4K' },
    { key: 'diamond', label: '菱形' },
  ];

  return (
    <div className={`gothic-stage ${IN_TAURI ? 'is-tauri' : ''}`}>
      <div className="gothic-window">
        {/* 顶部定制暗金无边框标题栏 */}
        <header className="gothic-titlebar" data-tauri-drag-region>
          <div className="titlebar-brand" data-tauri-drag-region>
            <ImperialReticleIcon />
            <span>战争黎明 4 · 联机标点</span>
          </div>
          <div className="titlebar-controls">
            <button
              type="button"
              className="win-btn"
              title="最小化"
              onClick={() => void handleWinAction('minimize')}
            >
              <Minus size={14} strokeWidth={1.6} />
            </button>
            <button
              type="button"
              className="win-btn"
              title="切换窗口大小"
              onClick={() => void handleWinAction('maximize')}
            >
              <Square size={11} strokeWidth={1.6} />
            </button>
            <button
              type="button"
              className="win-btn close"
              title="关闭"
              onClick={() => void handleWinAction('close')}
            >
              <X size={14} strokeWidth={1.6} />
            </button>
          </div>
        </header>

        {/* 战锤哥特史诗 Hero 头图区 */}
        <section className="gothic-hero">
          <img className="gothic-hero-bg" src={heroBg} alt="" />
          <div className="gothic-hero-scrim" />

          {/* 右上角实时连接状态 */}
          <div className={`hero-status ${status}`}>
            <span className="hero-status-dot" />
            <span>{statusText[status]}</span>
          </div>

          {/* 拱窗地图上的实时脉冲标点（颜色随玩家所选颜色动态同步） */}
          <div className="hero-beacon" style={{ color: settings.selfColor }}>
            <div className="hero-beacon-ring" />
            <div className="hero-beacon-ring-outer" />
            <div className="hero-beacon-wave" />
            <div className="hero-beacon-core" />
          </div>

          {/* 左侧标题与锻造金铜斜切主按钮 */}
          <div className="hero-content">
            <div>
              <h1 className="hero-title">联机标点</h1>
              <div className="hero-subtitle">游戏内悬浮标点</div>
            </div>

            <div>
              <button
                type="button"
                className={`btn-forge-gold ${overlayOpen ? 'active' : ''}`}
                disabled={overlayBusy}
                aria-pressed={overlayOpen}
                onClick={() => void handleToggleOverlay()}
              >
                <span className="btn-forge-inner">
                  {overlayOpen ? '悬浮窗已开启' : '开启悬浮窗'}
                </span>
              </button>
              <div className="hero-footnote">游戏需使用无边框窗口模式</div>
            </div>
          </div>
        </section>

        {/* 主体无外框极简操作流 */}
        <main className="gothic-body">
          <RoomPanel
            settings={settings}
            status={status}
            errorMessage={errorMessage}
            onChange={updateSettings}
            onCreateAndCopyInvite={handleCreateAndCopyInvite}
            onJoin={handleJoin}
            onLeave={handleLeave}
          />

          <div className="gothic-divider">
            <span className="gothic-diamond" />
          </div>

          {/* 底部单行分辨率校准 */}
          <section>
            <button
              type="button"
              className="calib-trigger"
              onClick={() => setShowCalib((v) => !v)}
            >
              <span className="calib-trigger-left">
                <Monitor size={18} strokeWidth={1.5} color="#cfc4b0" />
                分辨率校准
              </span>
              <span className="calib-trigger-right">
                {shortPresetLabel}
                {showCalib ? <ChevronUp size={16} /> : <ChevronDown size={16} />}
              </span>
            </button>

            {showCalib && (
              <div className="calib-drawer">
                <div className="calib-grid">
                  {presets.map((p) => {
                    const active = settings.calibration.presetName.includes(p.label);
                    return (
                      <button
                        key={p.key}
                        type="button"
                        className={`gothic-seg-btn ${active ? 'active' : ''}`}
                        onClick={() =>
                          updateSettings({ calibration: createPresetCalibration(p.key) })
                        }
                      >
                        {p.label}
                      </button>
                    );
                  })}
                </div>
                <button
                  type="button"
                  className="btn-gothic-action"
                  style={{ height: 34, marginTop: 0, fontSize: 12.5 }}
                  onClick={() => void handleTestPing()}
                >
                  发送测试标点到游戏悬浮窗
                </button>
              </div>
            )}
          </section>
        </main>
      </div>
    </div>
  );
}

export default App;
