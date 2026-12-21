import { useState, type KeyboardEvent } from 'react';
import { tr } from '../i18n.ts';
import { defaults, names, shortcut, chordOf, displayKey, reserved, type KeyMap } from '../shortcuts';
import { iconPaths } from './elements';

export function ShortcutSettings({ bindings, save }: { bindings: KeyMap; save: (bindings: KeyMap) => void }) {
  const [editing, record] = useState('');
  const [notice, warn] = useState('');
  const labels = names();
  function assign(key: string, chord: string) {
    if (reserved.has(chord)) return warn(tr('这个组合键已由系统或应用菜单使用。'));
    const duplicate = Object.keys(defaults).find(
      (k) => key !== k && chord && shortcut(bindings, k) === chord,
    );
    if (duplicate) return warn(tr('此快捷键已用于“{0}”，请另选。', labels[duplicate]!));
    const next = { ...bindings };
    if (chord === defaults[key]) delete next[key];
    else next[key] = chord;
    warn('');
    record('');
    save(next);
  }
  function capture(e: KeyboardEvent<HTMLButtonElement>, key: string) {
    if (editing !== key || e.nativeEvent.isComposing || e.keyCode === 229) return;
    if (e.key === 'Tab') {
      record('');
      return;
    }
    e.preventDefault();
    e.stopPropagation();
    if (['Meta', 'Control', 'Alt', 'Shift'].includes(e.key) || e.repeat) return;
    if (e.key === 'Escape') {
      warn('');
      record('');
      return;
    }
    if (e.key === 'Backspace' || e.key === 'Delete') return assign(key, '');
    const chord = chordOf(e.nativeEvent);
    if (!chord) return warn(tr('请使用字母、数字或 F1 至 F19。'));
    assign(key, chord);
  }
  return (
    <div className="key-list">
      <div className="keys-intro">
        <p>{tr('点击按键后输入新组合。退格键清除，Esc 取消。')}</p>
        <button
          className="secondary"
          data-pref="resetKeys"
          disabled={!Object.keys(bindings).length}
          onClick={() => {
            record('');
            warn('');
            save({});
          }}
        >
          {tr('恢复默认快捷键')}
        </button>
      </div>
      {notice && (
        <div className="key-warning" role="alert">
          {notice}
        </div>
      )}
      <div className="pref-box">
        {Object.keys(defaults).map((key) => {
          const value = shortcut(bindings, key);
          const label = labels[key]!;
          const active = key === editing;
          return (
            <div className="pref-row key-row" key={key}>
              <span className="pref-copy">{label}</span>
              <button
                className="key-binding"
                type="button"
                data-bind={key}
                aria-pressed={active}
                aria-label={label + ' ' + (active ? tr('请按键') : displayKey(value) || tr('未设置'))}
                onClick={(e) => {
                  e.currentTarget.focus();
                  record(active ? '' : key);
                  warn('');
                }}
                onBlur={() => {
                  if (active) record('');
                }}
                onKeyDown={(e) => capture(e, key)}
              >
                {active ? tr('请按键') : displayKey(value) || <span>{tr('未设置')}</span>}
              </button>
              <button
                type="button"
                className="icon key-reset"
                data-reset={key}
                title={tr('恢复默认快捷键')}
                aria-label={tr('恢复默认快捷键') + ' · ' + label}
                disabled={!Object.hasOwn(bindings, key)}
                onClick={() => assign(key, defaults[key]!)}
              >
                <svg
                  width="15"
                  height="15"
                  viewBox="0 0 24 24"
                  stroke="currentColor"
                  strokeWidth="1.7"
                  fill="none"
                  aria-hidden="true"
                >
                  <path d={iconPaths.undo} />
                </svg>
              </button>
            </div>
          );
        })}
      </div>
    </div>
  );
}
