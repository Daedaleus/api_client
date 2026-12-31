<script lang="ts">
  import { untrack } from 'svelte';

  import AppHeader from '../components/organisms/AppHeader.svelte';
  import DialogHost from '../components/organisms/DialogHost.svelte';
  import EnvironmentEditor from '../components/organisms/EnvironmentEditor.svelte';
  import KeysDialog from '../components/organisms/KeysDialog.svelte';
  import RecipientsDialog from '../components/organisms/RecipientsDialog.svelte';
  import CookiesDialog from '../components/organisms/CookiesDialog.svelte';
  import EnvironmentArea from '../components/organisms/EnvironmentArea.svelte';
  import FlowArea from '../components/organisms/FlowArea.svelte';
  import RunArea from '../components/organisms/RunArea.svelte';
  import ComparisonArea from '../components/organisms/ComparisonArea.svelte';
  import CurlImportDialog from '../components/organisms/CurlImportDialog.svelte';
  import SignalRDialog from '../components/organisms/SignalRDialog.svelte';
  import DefaultsPage from '../components/organisms/DefaultsPage.svelte';
  import GrpcMethodsPanel from '../components/organisms/GrpcMethodsPanel.svelte';
  import NavigationRail from '../components/organisms/NavigationRail.svelte';
  import QuickSearch from '../components/organisms/QuickSearch.svelte';
  import SettingsDialog from '../components/organisms/SettingsDialog.svelte';
  import RequestEditor from '../components/organisms/RequestEditor.svelte';
  import ResponseViewer from '../components/organisms/ResponseViewer.svelte';
  import StartPage from '../components/organisms/StartPage.svelte';
  import Sidebar from '../components/organisms/Sidebar.svelte';
  import SocketPanel from '../components/organisms/SocketPanel.svelte';
  import TabBar from '../components/organisms/TabBar.svelte';
  import TriesArea from '../components/organisms/TriesArea.svelte';
  import UpdateArea from '../components/organisms/UpdateArea.svelte';
  import Splitter from '../components/atoms/Splitter.svelte';
  import VersionNotice from '../components/molecules/VersionNotice.svelte';
  import type { Api } from '../lib/api';
  import type { Appearance } from '../lib/appearance.svelte';
  import { i18n } from '../lib/i18n/i18n.svelte';
  import { REQUEST_SHARE, SIDEBAR_WIDTH } from '../lib/layout.svelte';
  import { withCode } from '../lib/json-value';
  import { shortcutFor } from '../lib/shortcuts';
  import { Workspace } from '../lib/workspace/workspace.svelte';

  interface Props {
    api: Api;
    /** Theme and colours. */
    appearance: Appearance;
    /** Remembers open collections and chosen environments for the next start. */
    storage: Pick<Storage, 'getItem' | 'setItem'> | null;
  }

  let { api, storage, appearance }: Props = $props();

  // The page lives as long as the window; api and storage do not change.
  // svelte-ignore state_referenced_locally
  const workspace = new Workspace(api, storage);

  $effect(() => {
    let unsubscribe: (() => void) | undefined;
    let closed = false;
    void workspace.connect().then((stop) => {
      if (closed) stop();
      else unsubscribe = stop;
    });
    void workspace.restore();
    void workspace.version.start();
    const watching = api.onClose(() => workspace.mayQuit());
    return () => {
      closed = true;
      void watching.then((stop) => stop());
      unsubscribe?.();
    };
  });

  // Remember the open tabs – a moment after the last change, not per key.
  const REMEMBER_DELAY = 500;
  $effect(() => {
    // Read every tab's draft so typing counts as a change.
    JSON.stringify(workspace.tabs.all.map((tab) => [tab.key, tab.draft, tab.dirty]));
    void workspace.tabs.activeKey;
    const timer = setTimeout(() => workspace.rememberTabs(), REMEMBER_DELAY);
    return () => clearTimeout(timer);
  });

  // The same for the text of a flow.
  $effect(() => {
    void [workspace.flows.source, workspace.flows.selected, workspace.flows.dirty];
    const timer = setTimeout(() => workspace.flows.rememberDraft(), REMEMBER_DELAY);
    return () => clearTimeout(timer);
  });

  // The collection chosen for flows and runs moves on with the tab in front.
  $effect(() => {
    const { collectionId } = workspace.tabs;
    untrack(() => workspace.navigation.follow(collectionId));
  });

  const { layout } = workspace;
  /** The areas, to measure them when dragging starts. */
  let sidebarArea = $state<HTMLElement>();
  let editorArea = $state<HTMLElement>();
  let draftArea = $state<HTMLElement>();
  /** Pixels of one percent of the request's area. */
  const onePercent = () => (editorArea?.clientHeight || 100) / 100;

  function keydown(event: KeyboardEvent) {
    const action = shortcutFor(event);
    if (action === null) return;
    const tab = workspace.tabs.active;
    const { area } = workspace.navigation;
    switch (action) {
      case 'save':
        if (area === 'flows') {
          void workspace.flows.save();
          break;
        }
        if (area === 'environments') {
          void workspace.environmentTable.save();
          break;
        }
        if (area === 'runs' || area === 'update') return;
        if (workspace.tabs.page) {
          void workspace.defaults.save(workspace.tabs.page);
          break;
        }
        if (!tab?.saved) return;
        void workspace.save(tab);
        break;
      case 'newRequest':
        workspace.tabs.openScratch();
        break;
      case 'send':
        if (area === 'flows' || area === 'runs') {
          void (area === 'flows' ? workspace.flows.run('selected') : workspace.startRun());
          break;
        }
        if (area === 'environments' || area === 'update' || !tab || tab.sending) return;
        void workspace.send(tab);
        break;
      case 'closeTab':
      case 'nextTab':
      case 'previousTab': {
        // The tabs are only there with the requests.
        const front = workspace.tabs.active ?? workspace.tabs.page;
        if (workspace.navigation.besideRequests || !front) break;
        if (action === 'closeTab') void workspace.closeTab(front);
        else workspace.tabs.step(action === 'nextTab' ? 1 : -1);
        break;
      }
      case 'reopenTab':
        if (workspace.navigation.besideRequests) break;
        void workspace.reopenTab();
        break;
      case 'search':
        workspace.searching = true;
        break;
      case 'environment': {
        // Not there while an unsaved request is in front.
        const picker = document.querySelector<HTMLSelectElement>('.environment-picker__select');
        if (!picker) return;
        picker.focus();
        break;
      }
    }
    event.preventDefault();
  }
</script>

<!-- Back from an editor or git: collections may have changed on disk. -->
<svelte:window onkeydown={keydown} onfocus={() => void workspace.reloadCollections()} />

<div class="workspace-page">
  <AppHeader {workspace} />
  <VersionNotice version={workspace.version} />
  <div
    class="workspace-page__body"
    style:--sidebar-width={layout.sidebarWidth === null ? undefined : `${layout.sidebarWidth}px`}
  >
    <NavigationRail {workspace} />
    <div class="workspace-page__sidebar" bind:this={sidebarArea}>
      <Sidebar {workspace} />
    </div>
    <Splitter
      orientation="vertical"
      label={i18n.t('layout.sidebar')}
      measure={() => sidebarArea?.clientWidth ?? 0}
      value={layout.sidebarWidth}
      {...SIDEBAR_WIDTH}
      onresize={(width) => (layout.sidebarWidth = width)}
    />
    <main class="workspace-page__main">
      {#if workspace.navigation.area === 'flows'}
        <FlowArea {workspace} />
      {:else if workspace.navigation.area === 'runs'}
        {#if workspace.runMode === 'compare'}
          <ComparisonArea {workspace} />
        {:else if workspace.runMode === 'try'}
          <TriesArea {workspace} />
        {:else}
          <RunArea {workspace} />
        {/if}
      {:else if workspace.navigation.area === 'environments'}
        <EnvironmentArea {workspace} />
      {:else if workspace.navigation.area === 'update'}
        <UpdateArea update={workspace.sourceUpdate} />
      {:else if workspace.tabs.page || workspace.tabs.active}
        <!-- One bar for both, so it keeps focus and scroll position. -->
        <TabBar {workspace} />
        {#if workspace.tabs.page}
          {@const page = workspace.tabs.page}
          {#key page.key}
            <DefaultsPage
              {page}
              assist={workspace.scriptAssist}
              variableInfo={workspace.pageVariableInfo(page)}
              onmanual={() => void workspace.explainVariables()}
              onsave={() => void workspace.defaults.save(page)}
            />
          {/key}
        {:else if workspace.tabs.active}
          {@const tab = workspace.tabs.active}
          <div class="workspace-page__request">
            <div class="workspace-page__editor" bind:this={editorArea}>
              <div
                class="workspace-page__draft"
                class:workspace-page__draft--sized={layout.requestShare !== null}
                style:flex-basis={layout.requestShare === null
                  ? undefined
                  : `${layout.requestShare}%`}
                bind:this={draftArea}
              >
                <RequestEditor
                  {tab}
                  assist={workspace.scriptAssist}
                  onsend={() => workspace.send(tab)}
                  isGrpc={workspace.isGrpc(tab)}
                  onmethods={() => void workspace.openGrpcMethods(tab)}
                  isSocket={workspace.isSocket(tab)}
                  ondisconnect={() => void workspace.tabs.sockets.close(tab)}
                  onsave={() => workspace.save(tab)}
                  variables={workspace.variablesFor(tab)}
                  variableInfo={workspace.variableInfo(tab)}
                  onmanual={() => void workspace.explainVariables()}
                  onpickfile={() => workspace.pickFile()}
                  checksCertificates={workspace.checksCertificates(tab)}
                  oncookies={() => void workspace.openCookies(tab)}
                  oncopycurl={() => workspace.curlFor(tab)}
                  onexamples={() => workspace.examples.load(tab)}
                  ondeleteexample={(index) => workspace.examples.remove(tab, index)}
                  oncopysnippet={(language) => workspace.snippetFor(tab, language)}
                />
              </div>
              <Splitter
                orientation="horizontal"
                label={i18n.t('layout.request')}
                measure={() => (draftArea?.clientHeight ?? 0) / onePercent()}
                value={layout.requestShare}
                {...REQUEST_SHARE}
                pixels={onePercent}
                onresize={(share) => (layout.requestShare = share)}
              />
              {#if workspace.isSocket(tab)}
                <SocketPanel
                  connection={tab.socket}
                  bind:body={tab.draft.body}
                  hub={workspace.isHub(tab)}
                  onsend={() => void workspace.send(tab)}
                />
              {:else}
                <ResponseViewer
                  outcome={tab.outcome}
                  sending={tab.sending}
                  onsavebody={tab.outcomeRun === null
                    ? undefined
                    : () => workspace.saveResponse(tab)}
                  onsaveexample={workspace.examples.canSave(tab)
                    ? () => workspace.examples.saveFrom(tab)
                    : undefined}
                  comparables={workspace.comparables(tab)}
                  oncompare={() => void workspace.examples.load(tab)}
                  onscript={tab.draft.readOnly
                    ? undefined
                    : (code) => {
                        const { scripts } = tab.draft;
                        scripts.postResponse = withCode(scripts.postResponse, code);
                      }}
                />
              {/if}
            </div>
            {#if workspace.grpcMethods.tab === tab && workspace.isGrpc(tab)}
              <GrpcMethodsPanel grpc={workspace.grpcMethods} />
            {/if}
          </div>
        {/if}
      {:else if workspace.restored}
        <!-- Not before the last session's tabs are back: it would only flash. -->
        <StartPage {workspace} />
      {/if}
    </main>
  </div>
  {#if workspace.editing}
    <EnvironmentEditor
      draft={workspace.editing.draft}
      environments={workspace.collections.find(workspace.editing.collectionId)?.environments ?? []}
      error={workspace.collections.error}
      onsave={() => workspace.saveEnvironment()}
      oncancel={() => (workspace.editing = null)}
      ondelete={() => workspace.deleteEnvironment()}
    />
  {/if}
  <CurlImportDialog curl={workspace.curl} />
  <SignalRDialog signalr={workspace.signalr} />
  <QuickSearch {workspace} />
  <SettingsDialog
    settings={workspace.settings}
    {appearance}
    version={workspace.version}
    keys={workspace.keys}
  />
  {#if workspace.recipients.editing}
    <RecipientsDialog recipients={workspace.recipients} keys={workspace.keys} />
  {/if}
  <CookiesDialog cookies={workspace.cookies} />
  <KeysDialog keys={workspace.keys} />
  <DialogHost dialogs={workspace.dialogs} />
</div>

<style>
  .workspace-page {
    display: flex;
    flex-direction: column;
    height: 100%;
  }

  .workspace-page__body {
    flex: 1;
    min-height: 0;
    display: grid;
    /* Never higher than the window: the areas scroll on their own. */
    grid-template-rows: minmax(0, 1fr);
    grid-template-columns: 80px var(--sidebar-width, minmax(220px, 280px)) auto minmax(0, 1fr);
  }

  .workspace-page__sidebar {
    min-width: 0;
    display: grid;
    grid-template-rows: minmax(0, 1fr);
    grid-template-columns: minmax(0, 1fr);
  }

  /* As high as it has to be, until the user sets how it shares the space. */
  .workspace-page__draft {
    flex: none;
  }

  .workspace-page__draft--sized {
    --request-panel-height: none;

    overflow-y: auto;
  }

  .workspace-page__main {
    min-width: 0;
    display: flex;
    flex-direction: column;
  }

  .workspace-page__request {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-rows: minmax(0, 1fr);
    grid-template-columns: minmax(0, 1fr) fit-content(320px);
  }

  .workspace-page__editor {
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-s);
    padding: var(--space-l);
    overflow-y: auto;
  }
</style>
