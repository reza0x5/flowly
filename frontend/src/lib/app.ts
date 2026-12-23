import { api, ApiError, type Account, type Category, type Debt, type Me, type Workspace } from './api';
import { h, need } from './dom';
import { openTransaction } from './editors';

export interface Context {
  me: Me;
  workspace: Workspace;
  /** `/workspaces/{id}`, the prefix of every workspace-scoped request. */
  base: string;
  accounts: Account[];
  categories: Category[];
  debts: Debt[];
}

interface Page {
  load: (context: Context) => Promise<Node[]>;
  /** Drops page state that belongs to the previous workspace. */
  onSwitch?: () => void;
}

const WORKSPACE_KEY = 'flowly.workspace';

let page: Page;
let me: Me | undefined;
let workspace: Workspace;
let current: Context | undefined;
let generation = 0;

async function fetchPage(): Promise<[Context, Node[]]> {
  if (!me) {
    me = await api<Me>('GET', '/auth/me');
    const saved = localStorage.getItem(WORKSPACE_KEY);
    workspace = me.workspaces.find((w) => w.id === saved) ?? me.workspaces[0];
    renderSwitcher();
  }
  const base = `/workspaces/${workspace.id}`;
  const active = workspace;
  const [accounts, categories, debts] = await Promise.all([
    api<Account[]>('GET', `${base}/accounts`),
    api<Category[]>('GET', `${base}/categories`),
    api<Debt[]>('GET', `${base}/debts`),
  ]);
  const context = { me, workspace: active, base, accounts, categories, debts };
  return [context, await page.load(context)];
}

/** Reloads the page. A slower, older load never overwrites a newer one. */
export async function refresh() {
  const mine = ++generation;
  const main = need('#content');
  main.setAttribute('aria-busy', 'true');
  let nodes: Node[];
  try {
    const [context, loaded] = await fetchPage();
    if (mine !== generation) return;
    current = context;
    nodes = loaded;
  } catch (error) {
    if (mine !== generation) return;
    if (!(error instanceof ApiError)) console.error(error);
    nodes = [
      h(
        'section',
        { class: 'empty', role: 'alert' },
        h('h2', {}, 'Data belum bisa dimuat'),
        h('p', {}, error instanceof ApiError ? error.message : 'Terjadi kesalahan di halaman ini.'),
        h('button', { class: 'btn primary', type: 'button', onclick: refresh }, 'Coba lagi'),
      ),
    ];
  }
  main.replaceChildren(...nodes);
  main.removeAttribute('aria-busy');
}

/** Clears first so data from the previous workspace is never left on screen. */
function reset() {
  current = undefined;
  need('#content').replaceChildren(h('p', { class: 'loading', role: 'status' }, 'Memuat…'));
  void refresh();
}

function renderSwitcher() {
  need('#switcher').replaceChildren(
    ...me!.workspaces.map((w) =>
      h(
        'label',
        {},
        h('input', {
          type: 'radio',
          name: 'workspace',
          value: w.id,
          checked: w.id === workspace.id,
          onchange: () => {
            workspace = w;
            localStorage.setItem(WORKSPACE_KEY, w.id);
            page.onSwitch?.();
            reset();
          },
        }),
        h('span', {}, w.name),
      ),
    ),
  );
}

export function renameWorkspace(updated: Workspace) {
  me!.workspaces = me!.workspaces.map((w) => (w.id === updated.id ? updated : w));
  workspace = updated;
  renderSwitcher();
}

export function startPage(definition: Page) {
  page = definition;
  for (const button of document.querySelectorAll('[data-add]')) {
    button.addEventListener('click', () => {
      if (current) openTransaction(current);
    });
  }
  reset();
}
