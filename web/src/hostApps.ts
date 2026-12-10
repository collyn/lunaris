// The applications a Lunaris computer offers on their own (agent apps.json,
// server/src/host_settings.rs): each opens in the desktop app with its
// windows as windows of this computer. Everyone who may use the computer
// lists them (GET /api/hosts/{id}/apps); administrators set them up
// (GET/PUT /api/admin/hosts/{id}/apps).

/** An application as it is set up (common::AppConfigEntry). */
export type AppConfig = {
  /** 0: a new one (the computer numbers it). */
  id: number;
  name: string;
  path: string;
  args: string[];
  working_dir?: string | null;
  process_names: string[];
};

/** A program to add: running there now, or in its Start Menu. */
export type AppSuggestion = {
  name: string;
  path: string;
  args?: string[];
  working_dir?: string | null;
  process_names?: string[];
  /** A PNG data URL. */
  icon?: string | null;
  running?: boolean;
};

export type HostApps = {
  apps: AppConfig[];
  suggestions: AppSuggestion[];
  /** Icons (PNG data URLs) by application id. */
  icons?: Record<string, string>;
  supported: boolean;
};

/** What a person who may use the computer sees of one. */
export type AppChoice = { id: number; name: string; icon?: string | null };

/** A window open on the computer now ("window:<hwnd>"), to open on its own. */
export type OpenWindowChoice = { id: string; title: string; name: string; icon?: string | null };

/** The open windows the computer listed, as shown (only window ids). */
export function openWindowsOf(list: unknown): OpenWindowChoice[] {
  if (!Array.isArray(list)) return [];
  return list
    .filter((w): w is OpenWindowChoice =>
      typeof w?.id === 'string' && /^window:-?\d+$/.test(w.id) && typeof w?.title === 'string')
    .map(w => ({ id: w.id, title: w.title, name: typeof w.name === 'string' ? w.name : '', icon: safeIcon(w.icon) }));
}

/** The application a program to add becomes (numbered by the computer). */
export function appFromSuggestion(s: AppSuggestion): AppConfig {
  return {
    id: 0,
    name: s.name.trim().slice(0, MAX_APP_NAME),
    path: s.path,
    args: s.args ?? [],
    working_dir: s.working_dir ?? null,
    process_names: s.process_names ?? [],
  };
}

/** The programs to add that match what was typed (name or path), those
 *  already listed left out. */
export function filterSuggestions(suggestions: AppSuggestion[], apps: AppConfig[], query: string): AppSuggestion[] {
  const q = query.trim().toLowerCase();
  const listed = (s: AppSuggestion) =>
    apps.some(a => a.path.toLowerCase() === s.path.toLowerCase() && joinArgs(a.args) === joinArgs(s.args ?? []));
  return suggestions.filter(s => !listed(s) && (!q || s.name.toLowerCase().includes(q) || s.path.toLowerCase().includes(q)));
}

/** A picture is an icon only as a PNG data URL (what the computer sends). */
export function safeIcon(icon: unknown): string | null {
  return typeof icon === 'string' && icon.startsWith('data:image/png;base64,') ? icon : null;
}

/** The longest name, path and number of applications the computer takes
 *  (common::MAX_APP_NAME_CHARS, MAX_APP_PATH_CHARS, MAX_APPS). */
export const MAX_APP_NAME = 80;
export const MAX_APP_PATH = 1024;
export const MAX_APPS = 100;

/** A command line's arguments: split at spaces, "quoted" parts kept whole. */
export function splitArgs(text: string): string[] {
  const args: string[] = [];
  let current = '';
  let quoted = false;
  let started = false;
  for (const ch of text) {
    if (ch === '"') {
      quoted = !quoted;
      started = true;
    } else if (/\s/.test(ch) && !quoted) {
      if (started) args.push(current);
      current = '';
      started = false;
    } else {
      current += ch;
      started = true;
    }
  }
  if (started) args.push(current);
  return args;
}

/** The arguments as one line (those with spaces quoted). */
export function joinArgs(args: string[]): string {
  return args.map(a => (a === '' || /\s/.test(a) ? `"${a}"` : a)).join(' ');
}

/** Program names, one list: commas or new lines between them. */
export function splitNames(text: string): string[] {
  return text.split(/[,\n]/).map(s => s.trim()).filter(Boolean);
}

/** What is wrong with an application, in English (a t() key), or ''. */
export function appProblem(app: AppConfig): string {
  const name = app.name.trim();
  if (!name) return 'Give it a name';
  if (name.length > MAX_APP_NAME) return 'The name is too long';
  if (!app.path.trim()) return 'Give the program to start';
  if (app.path.length > MAX_APP_PATH) return 'The path is too long';
  return '';
}

/** The applications a person may open on a computer, or why not. */
export async function fetchAppChoices(
  apiBase: string,
  token: string,
  hostId: string,
): Promise<{ supported: boolean; apps: AppChoice[]; windows: OpenWindowChoice[] } | { error: string }> {
  try {
    const response = await fetch(`${apiBase}/api/hosts/${encodeURIComponent(hostId)}/apps`, {
      headers: { Authorization: `Bearer ${token}` },
    });
    const body = await response.json().catch(() => null);
    if (!response.ok) {
      if (body?.code === 'agent_too_old') return { error: 'Update the agent on that computer to open applications on their own.' };
      return { error: typeof body?.error === 'string' && body.error ? body.error : 'Could not list the applications' };
    }
    const apps: AppChoice[] = Array.isArray(body?.apps)
      ? body.apps
        .filter((a: unknown): a is AppChoice => typeof (a as AppChoice)?.id === 'number' && typeof (a as AppChoice)?.name === 'string')
        .map((a: AppChoice) => ({ id: a.id, name: a.name, icon: safeIcon(a.icon) }))
      : [];
    return { supported: !!body?.supported, apps, windows: openWindowsOf(body?.windows) };
  } catch {
    return { error: 'Could not reach the server' };
  }
}
