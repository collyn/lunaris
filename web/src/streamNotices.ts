// What the agent tells a viewer about its stream (EncoderStatus `notices`,
// agent bridge.rs): a screen another viewer set up, monitors left on or
// off for other viewers. Said once when the stream starts.

export type Translate = (text: string, ...args: (string | number)[]) => string;

/** The words for the agent's notices; null when there is nothing to say. */
export function noticeText(
  notices: readonly string[] | undefined,
  size: { width?: number; height?: number; fps?: number },
  t: Translate,
): string | null {
  if (!notices || notices.length === 0) return null;
  const mode = size.width && size.height
    ? `${size.width}×${size.height}${size.fps ? ` ${size.fps} Hz` : ''}`
    : size.fps ? `${size.fps} Hz` : '';
  const lines: string[] = [];
  if (notices.includes('monitors_off_elsewhere')) {
    lines.push(t("The computer's monitors are off: another viewer works on its virtual screen, so you see that one."));
  }
  if (notices.includes('screen_shared')) {
    lines.push(mode
      ? t('Another viewer uses the virtual screen: you share it as it is (%1). Its size and rate change when you are the only one left.', mode)
      : t('Another viewer uses the virtual screen: you share it as it is.'));
  } else if (notices.includes('rate_shared') && size.fps) {
    lines.push(t('Another viewer watches this screen: you share their stream at %1 FPS.', size.fps));
  }
  if (notices.includes('monitors_kept_on')) {
    lines.push(t("The computer's monitors stay on: other viewers are watching them."));
  }
  return lines.length ? lines.join(' ') : null;
}
