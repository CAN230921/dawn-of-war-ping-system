import { useEffect, useState } from 'react';
import { listenOverlayPing, listenOverlaySync } from '../api/tauri';
import type { ActivePing, OverlaySyncPayload } from '../types';
import { createPresetCalibration } from '../utils/calibration';

export function OverlayWindow() {
  const [pings, setPings] = useState<ActivePing[]>([]);
  const [sync, setSync] = useState<OverlaySyncPayload>(() => ({
    calibration: createPresetCalibration('1080p'),
    selfColor: '#3ddc97',
    callsign: '指挥官',
    pingDurationMs: 4500,
    connected: false,
    activeRoute: null,
  }));

  useEffect(() => {
    document.body.classList.add('overlay-body');
    return () => document.body.classList.remove('overlay-body');
  }, []);

  useEffect(() => {
    let unlistenPing: (() => void) | undefined;
    let unlistenSync: (() => void) | undefined;

    void listenOverlayPing((ping) => {
      setPings((prev) => [ping, ...prev].slice(0, 24));
    }).then((fn) => {
      unlistenPing = fn;
    });

    void listenOverlaySync((payload) => {
      setSync(payload);
    }).then((fn) => {
      unlistenSync = fn;
    });

    return () => {
      unlistenPing?.();
      unlistenSync?.();
    };
  }, []);

  useEffect(() => {
    const timer = window.setInterval(() => {
      const now = Date.now();
      setPings((prev) => prev.filter((p) => now - p.createdAt < sync.pingDurationMs));
    }, 250);
    return () => window.clearInterval(timer);
  }, [sync.pingDurationMs]);

  const { screenWidth, screenHeight, minimap } = sync.calibration;
  const minimapPoints = minimap
    .map((pt) => `${(pt.x / screenWidth) * 100},${(pt.y / screenHeight) * 100}`)
    .join(' ');

  return (
    <div className="overlay-root">
      <svg
        viewBox="0 0 100 100"
        preserveAspectRatio="none"
        style={{ position: 'fixed', inset: 0, width: '100vw', height: '100vh', pointerEvents: 'none' }}
      >
        <polygon
          points={minimapPoints}
          fill="none"
          stroke="rgba(224, 180, 90, 0.25)"
          strokeWidth="0.15"
          strokeDasharray="0.5 0.5"
        />
      </svg>

      <div className="overlay-hud">
        DOW4 PING · {sync.connected ? 'ONLINE' : 'STANDBY'}
      </div>

      {pings.map((ping) => (
        <div
          key={ping.id}
          style={{
            position: 'fixed',
            left: `${(ping.minimapPoint.x / screenWidth) * 100}vw`,
            top: `${(ping.minimapPoint.y / screenHeight) * 100}vh`,
            color: ping.color,
            pointerEvents: 'none',
          }}
        >
          <div className="ping-ring" />
          <div className="ping-core" />
          <div className="ping-tag">{ping.label}</div>
        </div>
      ))}
    </div>
  );
}
