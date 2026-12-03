import { useState } from 'react';
import { Check, Copy, Plus, Settings, Volume2, VolumeX } from 'lucide-react';
import type { ConnectionStatus, ProfileSettings, RouteMode } from '../types';

interface RoomPanelProps {
  settings: ProfileSettings;
  status: ConnectionStatus;
  errorMessage: string | null;
  onChange: (patch: Partial<ProfileSettings>) => void;
  onCreateAndCopyInvite: () => Promise<void>;
  onJoin: () => Promise<void>;
  onLeave: () => Promise<void>;
}

const COLOR_PRESETS = ['#5ee8a8', '#4ea6f7', '#f2bf69', '#f46a36', '#df5460', '#9963f6'];

const ROUTES: Array<{ mode: RouteMode; label: string }> = [
  { mode: 'auto', label: '智能选路' },
  { mode: 'aliyun', label: '阿里云' },
  { mode: 'cloudflare', label: 'CF 线路' },
];

export function RoomPanel({
  settings,
  status,
  errorMessage,
  onChange,
  onCreateAndCopyInvite,
  onJoin,
  onLeave,
}: RoomPanelProps) {
  const [copied, setCopied] = useState(false);
  const [showUrls, setShowUrls] = useState(false);

  const isConnected = status === 'connected';
  const isConnecting = status === 'connecting';
  const hasInvite = settings.invite.trim().length > 0;

  const handleCopy = async () => {
    if (!settings.invite) return;
    try {
      await navigator.clipboard.writeText(settings.invite);
      setCopied(true);
      setTimeout(() => setCopied(false), 1500);
    } catch {
      // 忽略剪贴板权限限制
    }
  };

  const handleCreate = async () => {
    await onCreateAndCopyInvite();
    setCopied(true);
    setTimeout(() => setCopied(false), 1500);
  };

  return (
    <>
      {/* 区块 1：联机房间 */}
      <section>
        <div className="section-head">
          <h2 className="section-title">联机房间</h2>
          <button
            type="button"
            className="gold-link-btn"
            disabled={isConnected || isConnecting}
            onClick={() => void handleCreate()}
          >
            {copied ? <Check size={14} color="#5ee8a8" /> : <Plus size={14} />}
            {copied ? '已生成并复制' : '建房并复制'}
          </button>
        </div>

        <div className="input-wrap">
          <input
            className={`gothic-input ${hasInvite ? 'mono' : ''}`}
            value={settings.invite}
            disabled={isConnected || isConnecting}
            onChange={(e) => onChange({ invite: e.target.value.trim().toLowerCase() })}
            placeholder="粘贴 32 位邀请码"
          />
          <button
            type="button"
            className="input-inline-action"
            title="复制邀请码"
            disabled={!hasInvite}
            onClick={() => void handleCopy()}
          >
            {copied ? <Check size={15} color="#5ee8a8" /> : <Copy size={15} />}
          </button>
        </div>

        {!isConnected ? (
          <button
            type="button"
            className={`btn-gothic-action ${hasInvite ? 'ready' : ''}`}
            disabled={isConnecting || !hasInvite}
            onClick={() => void onJoin()}
          >
            {isConnecting ? '正在连接...' : '加入房间'}
          </button>
        ) : (
          <button
            type="button"
            className="btn-gothic-action danger"
            onClick={() => void onLeave()}
          >
            退出房间
          </button>
        )}

        {errorMessage && <div className="error-strip">{errorMessage}</div>}
      </section>

      <div className="gothic-divider">
        <span className="gothic-diamond" />
      </div>

      {/* 区块 2：中转线路 */}
      <section>
        <div className="section-head">
          <h2 className="section-title">中转线路</h2>
          <button
            type="button"
            className="icon-ghost-btn"
            title="自定义中继服务器地址"
            onClick={() => setShowUrls((v) => !v)}
          >
            <Settings size={17} strokeWidth={1.6} />
          </button>
        </div>

        <div className="gothic-segmented">
          {ROUTES.map((item) => (
            <button
              key={item.mode}
              type="button"
              className={`gothic-seg-btn ${settings.routeMode === item.mode ? 'active' : ''}`}
              disabled={isConnected || isConnecting}
              onClick={() => onChange({ routeMode: item.mode })}
            >
              {item.label}
            </button>
          ))}
        </div>

        {showUrls && (
          <div className="url-drawer">
            <div>
              <label>国内阿里云地址</label>
              <input
                className="gothic-input mono"
                style={{ height: 34, paddingRight: 12 }}
                value={settings.aliyunUrl}
                disabled={isConnected || isConnecting}
                onChange={(e) => onChange({ aliyunUrl: e.target.value })}
              />
            </div>
            <div>
              <label>海外 Cloudflare 地址</label>
              <input
                className="gothic-input mono"
                style={{ height: 34, paddingRight: 12 }}
                value={settings.cloudflareUrl}
                disabled={isConnected || isConnecting}
                onChange={(e) => onChange({ cloudflareUrl: e.target.value })}
              />
            </div>
          </div>
        )}
      </section>

      <div className="gothic-divider">
        <span className="gothic-diamond" />
      </div>

      {/* 区块 3：我的标点样式 */}
      <section>
        <div className="section-head">
          <h2 className="section-title">我的标点样式</h2>
          <button
            type="button"
            className="icon-ghost-btn"
            title={settings.soundEnabled ? '提示音：已开启' : '提示音：已静音'}
            onClick={() => onChange({ soundEnabled: !settings.soundEnabled })}
          >
            {settings.soundEnabled ? (
              <Volume2 size={18} strokeWidth={1.6} />
            ) : (
              <VolumeX size={18} strokeWidth={1.6} />
            )}
          </button>
        </div>

        <div className="style-row">
          <span className="style-label">呼号</span>
          <input
            className="gothic-input"
            style={{ height: 36, paddingRight: 12 }}
            value={settings.callsign}
            onChange={(e) => onChange({ callsign: e.target.value })}
            maxLength={16}
            placeholder="指挥官"
          />
        </div>

        <div className="style-row">
          <span className="style-label">标点颜色</span>
          <div className="gothic-swatches">
            {COLOR_PRESETS.map((c) => (
              <button
                key={c}
                type="button"
                className={`gothic-swatch ${settings.selfColor === c ? 'selected' : ''}`}
                style={{ background: c }}
                aria-label={`标点颜色 ${c}`}
                onClick={() => onChange({ selfColor: c })}
              />
            ))}
          </div>
        </div>
      </section>
    </>
  );
}
