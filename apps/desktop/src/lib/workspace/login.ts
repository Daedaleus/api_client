// Downloads that may need a login.

import { toUserText } from '../errors';
import { LOGIN_REQUIRED, type Login } from '../types';
import type { Dialogs } from './dialogs.svelte';

/**
 * Runs `download`; if the server asks for a login, the user is asked until
 * it fits. Resolves to `null` if they cancel; other errors are passed on.
 */
export async function withLogin<T>(
  dialogs: Dialogs,
  download: (login: Login | null) => Promise<T>,
): Promise<T | null> {
  let login: Login | null = null;
  for (;;) {
    try {
      return await download(login);
    } catch (error) {
      const reason = toUserText(error);
      if (reason.key !== LOGIN_REQUIRED) throw error;
      login = await dialogs.askLogin(
        { key: 'import.title_login', args: {} },
        login ? { key: 'import.login_rejected', args: reason.args } : reason,
        { key: 'import.login_note', args: {} },
        login?.username,
      );
      if (!login) return null;
    }
  }
}
