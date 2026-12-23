import { ApiError } from './api';
import { h } from './dom';
import { groupDigits } from './format';

export interface Option {
  value: string;
  label: string;
}

let nextId = 0;

function field(name: string, label: string, control: HTMLElement, hint = '') {
  const id = `f${nextId++}`;
  control.id = id;
  control.setAttribute('aria-describedby', `${id}-help`);
  return h(
    'div',
    { class: 'field', 'data-field': name },
    h('label', { for: id }, label),
    control,
    h('p', { class: 'help', id: `${id}-help`, 'data-hint': hint }, hint),
  );
}

export function textField(
  name: string,
  label: string,
  props: Record<string, unknown> = {},
  hint = '',
) {
  return field(name, label, h('input', { name, type: 'text', autocomplete: 'off', ...props }), hint);
}

export function amountField(
  name: string,
  label: string,
  value: number | '' = '',
  { big = false, hint = '' } = {},
) {
  const input = h('input', {
    name,
    type: 'text',
    inputmode: 'numeric',
    autocomplete: 'off',
    placeholder: '0',
    class: big ? 'amount-input' : 'num',
    value: value === '' ? '' : groupDigits(String(value)),
  });
  input.addEventListener('input', () => {
    // Keep the caret after the same digit once separators move.
    const caret = input.selectionStart ?? input.value.length;
    const digitsAfter = input.value.slice(caret).replace(/\D/g, '').length;
    input.value = groupDigits(input.value);
    let position = input.value.length;
    for (let left = digitsAfter; left > 0 && position > 0; position--) {
      if (/\d/.test(input.value[position - 1])) left--;
    }
    input.setSelectionRange(position, position);
  });
  return field(name, label, input, hint);
}

export function selectField(name: string, label: string, options: Option[], value?: string) {
  const select = h(
    'select',
    { name },
    ...options.map((o) => h('option', { value: o.value, selected: o.value === value }, o.label)),
  );
  return field(name, label, select);
}

/** Radio group shown as a segmented control or as wrapping chips. */
export function choiceField(
  name: string,
  label: string,
  options: Option[],
  value: string | undefined,
  look: 'segment' | 'chips',
) {
  return h(
    'fieldset',
    { class: 'field', 'data-field': name },
    h('legend', { class: look === 'segment' ? 'sr-only' : undefined }, label),
    h(
      'div',
      { class: look },
      ...options.map((o) =>
        h(
          'label',
          {},
          h('input', { type: 'radio', name, value: o.value, checked: o.value === value }),
          h('span', {}, o.label),
        ),
      ),
    ),
    h('p', { class: 'help', 'data-hint': '' }),
  );
}

function showErrors(form: HTMLFormElement, error?: unknown) {
  for (const box of form.querySelectorAll<HTMLElement>('[data-field]')) {
    const help = box.querySelector<HTMLElement>('.help');
    if (help) help.textContent = help.dataset.hint ?? '';
    box.classList.remove('is-invalid');
    box.querySelector('[aria-invalid]')?.removeAttribute('aria-invalid');
  }
  const general = form.querySelector<HTMLElement>('.form-error')!;
  general.textContent = '';
  if (!error) return;

  if (!(error instanceof ApiError)) console.error(error);
  const message = error instanceof ApiError ? error.message : 'Terjadi kesalahan. Coba lagi.';
  const box =
    error instanceof ApiError && error.field
      ? form.querySelector<HTMLElement>(`[data-field="${error.field}"]`)
      : null;
  if (!box) {
    general.textContent = message;
    return;
  }
  box.classList.add('is-invalid');
  box.querySelector<HTMLElement>('.help')!.textContent = message;
  const control = box.querySelector<HTMLElement>('input, select');
  control?.setAttribute('aria-invalid', 'true');
  control?.focus();
}

/** Runs one action at a time with the whole form locked, showing API errors. */
async function run(form: HTMLFormElement, trigger: HTMLElement, action: () => Promise<void>) {
  if (form.getAttribute('aria-busy') === 'true') return;
  form.setAttribute('aria-busy', 'true');
  trigger.classList.add('is-loading');
  try {
    showErrors(form);
    await action();
  } catch (error) {
    showErrors(form, error);
  } finally {
    form.removeAttribute('aria-busy');
    trigger.classList.remove('is-loading');
  }
}

export function bindForm(form: HTMLFormElement, submit: (data: FormData) => Promise<void>) {
  form.addEventListener('submit', (event) => {
    event.preventDefault();
    const data = new FormData(form);
    void run(form, form.querySelector<HTMLElement>('[type=submit]')!, () => submit(data));
  });
}

interface Extra {
  label: string;
  /** When set, the first click only asks this question. */
  confirm?: string;
  action: () => Promise<void>;
}

export function openForm(options: {
  title: string;
  body: Node[];
  submitLabel?: string;
  submit: (data: FormData) => Promise<void>;
  extra?: Extra;
}) {
  const { title, body, submitLabel = 'Simpan', submit, extra } = options;
  const dialog = h('dialog', { 'aria-label': title });
  const close = () => dialog.close();

  const form = h(
    'form',
    { method: 'dialog' },
    h(
      'header',
      { class: 'dialog-head' },
      h('h2', {}, title),
      h('button', { type: 'button', class: 'btn quiet', onclick: close }, 'Batal'),
    ),
    h('div', { class: 'dialog-body' }, ...body),
    h('p', { class: 'form-error', role: 'alert' }),
  );
  const footer = h('footer', { class: 'dialog-foot' });
  if (extra) {
    let armed = !extra.confirm;
    const button = h('button', { type: 'button', class: 'btn danger' }, extra.label);
    button.addEventListener('click', () => {
      if (!armed) {
        armed = true;
        button.textContent = extra.confirm!;
        return;
      }
      void run(form, button, async () => {
        await extra.action();
        close();
      });
    });
    footer.append(button);
  }
  footer.append(h('button', { type: 'submit', class: 'btn primary' }, submitLabel));
  form.append(footer);

  bindForm(form, async (data) => {
    await submit(data);
    close();
  });
  dialog.append(form);
  dialog.addEventListener('close', () => dialog.remove());
  document.body.append(dialog);
  dialog.showModal();
  return form;
}
