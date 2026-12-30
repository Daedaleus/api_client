// The entries of the sidebar's menus. Built when a menu opens, so labels
// are in the current language.

import { i18n } from '../i18n/i18n.svelte';
import { entry, separator, type MenuItem } from '../menu';
import type { CollectionView, ProjectView, TreeItemView } from '../types';
import type { AnyTab } from './tabs.svelte';
import type { Workspace } from './workspace.svelte';

/** "New": requests, collections and imports (opening is a button of its own). */
export function newMenu(workspace: Workspace): MenuItem[] {
  return [
    entry(
      'new-request',
      i18n.t('collection.new_request'),
      () => workspace.tabs.openScratch(),
      i18n.t('shortcut.new_request'),
    ),
    entry('new-collection', i18n.t('menu.new_collection'), () => workspace.createCollection()),
    separator,
    entry('import', i18n.t('menu.import'), [
      entry('import-postman', i18n.t('menu.import_postman'), () =>
        workspace.importCollection('postman'),
      ),
      entry('import-insomnia', i18n.t('menu.import_insomnia'), () =>
        workspace.importCollection('insomnia'),
      ),
      entry('import-openapi', i18n.t('menu.import_openapi'), () =>
        workspace.importCollection('openapi'),
      ),
      entry('import-wsdl', i18n.t('menu.import_wsdl'), () => workspace.importCollection('wsdl')),
      entry('import-har', i18n.t('menu.import_har'), () => workspace.importCollection('har')),
      entry('import-bruno', i18n.t('menu.import_bruno'), () => workspace.importCollection('bruno')),
      entry('import-url', i18n.t('menu.import_url'), () => workspace.importFromUrl()),
      separator,
      entry('import-curl', i18n.t('menu.import_curl'), () => workspace.curl.openImport()),
    ]),
    separator,
    entry('read-signalr', i18n.t('menu.read_signalr'), () => workspace.signalr.open()),
  ];
}

/** Closing one or several tabs. */
export function tabMenu(workspace: Workspace, tab: AnyTab): MenuItem[] {
  const { all } = workspace.tabs;
  const others = all.filter(({ key }) => key !== tab.key);
  const right = all.slice(all.findIndex(({ key }) => key === tab.key) + 1);
  return [
    entry(
      'close-tab',
      i18n.t('tab.close'),
      () => workspace.closeTab(tab),
      i18n.t('shortcut.close_tab'),
    ),
    ...(others.length > 0
      ? [entry('close-others', i18n.t('tab.close_others'), () => workspace.closeTabs(others))]
      : []),
    ...(right.length > 0
      ? [entry('close-right', i18n.t('tab.close_right'), () => workspace.closeTabs(right))]
      : []),
    entry('close-all', i18n.t('tab.close_all'), () => workspace.closeTabs([...all])),
    ...(workspace.tabs.canReopen
      ? [
          separator,
          entry(
            'reopen-tab',
            i18n.t('tab.reopen'),
            () => workspace.reopenTab(),
            i18n.t('shortcut.reopen_tab'),
          ),
        ]
      : []),
  ];
}

/** The projects to choose from and what can be done with the chosen one. */
export function projectMenu(workspace: Workspace): MenuItem[] {
  const { known, current } = workspace.projects;
  const choices = known
    .filter(({ root }) => root !== current?.root)
    .map(({ root, name }) => entry('project', name, () => workspace.chooseProject(root)));
  if (current) {
    choices.unshift(
      entry('no-project', i18n.t('project.all'), () => workspace.chooseProject(null)),
    );
  }
  return [
    ...choices,
    ...(choices.length > 0 ? [separator] : []),
    entry('new-project', i18n.t('project.new'), () => workspace.createProject()),
    entry('open-project', i18n.t('project.open'), () => workspace.openProject()),
    ...(current ? [separator, ...currentProjectMenu(workspace, current)] : []),
  ];
}

function currentProjectMenu(workspace: Workspace, project: ProjectView): MenuItem[] {
  const { projects, collections } = workspace;
  const others = collections.collections.filter(
    ({ root, temporary }) => !temporary && !projects.lists(root),
  );
  const add = others.map(({ root, name }) =>
    entry('add-collection', name, () => projects.add(project.root, root)),
  );
  const changes: MenuItem[] = project.readOnly
    ? []
    : [
        ...(add.length > 0 ? [entry('add', i18n.t('project.add_collection'), add)] : []),
        entry('rename-project', i18n.t('project.rename'), () => workspace.renameProject()),
      ];
  return [
    ...changes,
    entry('forget-project', i18n.t('project.forget'), () => projects.forget(project.root)),
  ];
}

/** Into a project, or out of the chosen one. */
function membershipMenu(workspace: Workspace, collection: CollectionView): MenuItem[] {
  if (collection.temporary) return [];
  const { projects } = workspace;
  const { root } = collection;
  const { current } = projects;
  if (current && projects.lists(root)) {
    if (current.readOnly) return [];
    return [
      entry('leave-project', i18n.t('project.remove_collection', { name: current.name }), () =>
        projects.remove(root),
      ),
    ];
  }
  const known = projects.known.map((project) =>
    entry('into-project', project.name, () => projects.add(project.root, root)),
  );
  return [
    entry('into', i18n.t('project.into'), [
      ...known,
      ...(known.length > 0 ? [separator] : []),
      entry('into-new-project', i18n.t('project.new'), () => workspace.createProject(collection)),
    ]),
  ];
}

/** What can be done with an open collection. */
export function collectionMenu(workspace: Workspace, collection: CollectionView): MenuItem[] {
  const id = collection.id;
  const unsaved: MenuItem[] = collection.temporary
    ? [
        entry('save-as', i18n.t('menu.save_collection_as'), () => workspace.saveCollectionAs(id)),
        separator,
      ]
    : [];
  return [
    ...unsaved,
    entry('new-request', i18n.t('collection.new_request'), () => workspace.newRequest(id, id)),
    entry('new-folder', i18n.t('collection.new_folder'), () => workspace.newFolder(id, id)),
    entry('run', i18n.t('collection.run'), () => workspace.openRunner(id, id, collection.name)),
    entry('compare', i18n.t('collection.compare'), () =>
      workspace.openComparison(id, id, collection.name),
    ),
    entry('flows', i18n.t('collection.flows'), () => workspace.openFlows(id)),
    entry('settings', i18n.t('collection.variables'), () => workspace.defaults.open(id, id)),
    entry('cookies', i18n.t('collection.cookies'), () =>
      workspace.cookies.open(id, collection.name),
    ),
    entry('export-postman', i18n.t('collection.export_postman'), () =>
      workspace.exportCollection(id),
    ),
    entry('export-playwright', i18n.t('collection.export_playwright'), () =>
      workspace.exportCollection(id, 'playwright'),
    ),
    separator,
    entry('rename', i18n.t('collection.rename'), () => workspace.renameCollection(collection)),
    entry('update', i18n.t('update.menu'), [
      entry('update-url', i18n.t('update.from_url'), () => workspace.updateFromUrl(id)),
      entry('update-file', i18n.t('update.from_file'), () => workspace.updateFromFile(id)),
    ]),
    ...membershipMenu(workspace, collection),
    entry('reload', i18n.t('collection.reload'), () => workspace.reloadCollection(id)),
    entry('close', i18n.t('collection.close'), () => workspace.closeCollection(id)),
  ];
}

/** What can be done with a folder or request in the tree. */
export function treeItemMenu(
  workspace: Workspace,
  collectionId: string,
  item: TreeItemView,
): MenuItem[] {
  const common: MenuItem[] = [
    entry('rename', i18n.t('collection.rename'), () => workspace.rename(collectionId, item)),
    entry('duplicate', i18n.t('collection.duplicate'), () =>
      workspace.duplicate(collectionId, item),
    ),
    entry('move', i18n.t('collection.move'), [
      entry('move-up', i18n.t('collection.move_up'), () =>
        workspace.moveBy(collectionId, item, -1),
      ),
      entry('move-down', i18n.t('collection.move_down'), () =>
        workspace.moveBy(collectionId, item, 1),
      ),
      entry('move-to', i18n.t('collection.move_to'), () => workspace.moveTo(collectionId, item)),
    ]),
    separator,
    entry('delete', i18n.t('collection.delete'), () => workspace.remove(collectionId, item)),
  ];
  if (item.kind !== 'folder') {
    return [
      entry('try', i18n.t('collection.try_values'), () =>
        workspace.openTries(collectionId, item.id, item.name),
      ),
      separator,
      ...common,
    ];
  }
  return [
    entry('new-request', i18n.t('collection.new_request'), () =>
      workspace.newRequest(collectionId, item.id),
    ),
    entry('new-folder', i18n.t('collection.new_folder'), () =>
      workspace.newFolder(collectionId, item.id),
    ),
    entry('run', i18n.t('collection.run'), () =>
      workspace.openRunner(collectionId, item.id, item.name),
    ),
    entry('compare', i18n.t('collection.compare'), () =>
      workspace.openComparison(collectionId, item.id, item.name),
    ),
    entry('settings', i18n.t('collection.variables'), () =>
      workspace.defaults.open(collectionId, item.id),
    ),
    separator,
    ...common,
  ];
}
