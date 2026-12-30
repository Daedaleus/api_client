import { getCurrentWindow } from '@tauri-apps/api/window';
import { open, save } from '@tauri-apps/plugin-dialog';

import type { Api } from './api';
import { commands, events } from './bindings';
import { i18n } from './i18n/i18n.svelte';

/** The backend inside the Tauri window, through the generated bindings. */
export const tauriApi: Api = {
  execute: (command) => commands.execute(command),
  query: (query) => commands.query(query),
  assist: (request) => commands.assist(request),
  importUrl: (url, login) => commands.importUrl(url, login),
  checkUpdateFromUrl: (collectionId, url, login) =>
    commands.checkUpdateFromUrl(collectionId, url, login),
  grpcMethods: (request) => commands.grpcMethods(request),
  appVersion: () => commands.appVersion(),
  checkVersion: () => commands.checkVersion(),
  openPage: async (page) => {
    await commands.openPage(page, i18n.locale);
  },
  onEvent: (handler) => events.appEventMessage.listen((event) => handler(event.payload)),
  onClose: (mayClose) =>
    getCurrentWindow().onCloseRequested(async (event) => {
      if (!(await mayClose())) event.preventDefault();
    }),
  pickFolder: async (options = {}) => {
    const { title } = options;
    const picked = await open({
      directory: true,
      multiple: false,
      ...(title === undefined ? {} : { title }),
    });
    return typeof picked === 'string' ? picked : null;
  },
  pickFile: async (options = {}) => {
    const picked = await open({ directory: false, multiple: false, ...options });
    return typeof picked === 'string' ? picked : null;
  },
  pickSaveFile: async (options = {}) => {
    const picked = await save(options);
    return typeof picked === 'string' ? picked : null;
  },
};
