// Rust returns human-readable diagnostics on the existing IPC, CLI and MCP
// protocols. Only these known message templates may be interpolated.
// Long patterns precede shorter ones such as the plain save notification.
import templates from './host-templates.json' with { type: 'json' };
export const hostTemplates = templates.map((key) => ({ key, parts: key.split(/\{\d+\}/g) }));
