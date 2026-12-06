import { useMemo, type Context, type ReactNode } from 'react';

import { PreviewCore, type RendererCore } from '@app/roots/renderer-core';
import type { MainRoot } from '@app/roots/main-root';
import type { AppWindowStores } from '@app/roots/app-window-stores';
import { RendererCoreContext } from '@app/roots/root-store-context';
import { MainRootContext } from '@app/roots/main-root-context';
import { PlayerContext } from '@entities/player/player-context';
import { CarsContext } from '@entities/cars/cars-context';
import { SessionContext } from '@entities/session/session-context';
import { EnvironmentContext } from '@entities/environment/environment-context';
import { SimPerfContext } from '@entities/sim-perf/sim-perf-context';
import { BackendComputedContext } from '@entities/cars/computed-context';
import { ChatContext } from '@entities/chat/chat-context';
import { PlayerPositionContext } from '@entities/player/player-position-context';
import { SimContext } from '@entities/sim/sim-context';
import { FlagsContext } from '@entities/flags/flags-context';
import { IncidentsWidgetContext } from '@entities/incidents/incidents-context';
import { RadarWidgetContext } from '@entities/radar/radar-context';
import { PitServiceWidgetContext } from '@features/pit-service/pit-service-context';
import { TrackMapWidgetContext } from '@entities/track/track-map-context';
import { TrackRotationContext } from '@entities/track/track-rotation-context';
import { LayoutToastContext } from '@entities/layout/layout-toast-context';
import { LiveWidgetsContext } from '@entities/layout/live-widgets-context';
import { MainLiveWidgetsContext } from '@entities/layout/main-live-widgets-context';
import { DisplaysContext } from '@entities/layout/displays-context';
import { CarCatalogueContext } from '@entities/cars/car-catalogue-context';
import { WidgetDefaultsContext } from '@entities/widget/widget-defaults-context';
import { LayoutsContext } from '@entities/layout/layouts-context';
import { SettingsMutationLogContext } from '@entities/layout/mutation-log-context';
import { LayoutEditorContext } from '@features/layout-editor/layout-editor-context';
import { LayoutEditorUiContext } from '@features/layout-editor/layout-editor-ui-context';
import { AppSettingsContext } from '@entities/app-settings/app-settings-context';
import { UnitsContext } from '@entities/app-settings/units-context';
import { WidgetAutoHideContext } from '@features/widget-auto-hide/widget-auto-hide-context';
import { SettingsPanelUiContext } from '@entities/widget/settings-panel-ui-context';
import { BindingsContext } from '@features/hotkey-bindings/bindings-context';
import { BindingsUiContext } from '@features/hotkey-bindings/bindings-ui-context';
import { MainNavigationContext } from '@features/main-navigation/main-navigation-context';
import { HeaderAppearanceContext } from '@features/header-appearance/header-appearance-context';
import { AppLinksContext } from '@features/app-links/app-links-context';
import { DeviceInputContext } from '@features/hotkey-bindings/device-input-context';
import { FpsDiagnosticsContext } from '@features/diagnostics/fps-diagnostics-context';
import { DiagnosticsExportContext } from '@features/diagnostics/diagnostics-export-context';
import { LayoutFilesContext } from '@features/layout-files/layout-files-context';
import { TelemetryInspectorContext } from '@features/telemetry-inspector/telemetry-inspector-context';
import { TwitchAuthContext } from '@features/twitch-auth/twitch-auth-context';
import { AppUpdateContext } from '@features/app-update/app-update-context';
import { CompanionAppsContext } from '@features/companion-apps/companion-apps-context';
import { VoiceCrewContext } from '@features/voice-crew/voice-crew-context';
import { StatisticsContext } from '@features/statistics/statistics-context';
import { LapAnalysisContext } from '@features/lap-analysis/lap-analysis-context';
import { RemoteDevicesContext } from '@features/remote-screens/remote-devices-context';
import { WidgetHostContext } from '@widgets/widget-host-context';
import {
  PreviewWorldContext,
  type PreviewWorld,
} from '@features/preview/preview-host-context';

/** One context and the store it holds — typed together, so a wrong store is a compile error here. */
interface ProvidedStore {
  StoreContext: Context<unknown>;
  value: unknown;
}

const provide = <Store,>(
  StoreContext: Context<Store | null>,
  value: Store
): ProvidedStore => ({ StoreContext: StoreContext as Context<unknown>, value });

const coreStores = (core: RendererCore): ProvidedStore[] => [
  provide(RendererCoreContext, core),
  provide(WidgetHostContext, core),
  provide(PlayerContext, core.player),
  provide(CarsContext, core.cars),
  provide(SessionContext, core.session),
  provide(EnvironmentContext, core.environment),
  provide(SimPerfContext, core.simPerf),
  provide(BackendComputedContext, core.backendComputed),
  provide(ChatContext, core.chat),
  provide(PlayerPositionContext, core.playerPosition),
  provide(SimContext, core.sim),
  provide(FlagsContext, core.flags),
  provide(IncidentsWidgetContext, core.incidentsWidget),
  provide(RadarWidgetContext, core.radar),
  provide(PitServiceWidgetContext, core.pitServiceWidget),
  provide(TrackMapWidgetContext, core.trackMapWidget),
  provide(LiveWidgetsContext, core.liveWidgets),
  provide(LayoutToastContext, core.layoutToast),
  provide(WidgetDefaultsContext, core.widgetDefaults),
  provide(LayoutsContext, core.layouts),
  provide(SettingsMutationLogContext, core.settingsMutations),
  provide(AppSettingsContext, core.appSettings),
  provide(UnitsContext, core.units),
  provide(WidgetAutoHideContext, core.widgetAutoHide),
];

const appWindowStores = (stores: AppWindowStores): ProvidedStore[] => [
  provide(BindingsContext, stores.bindings),
  provide(SettingsPanelUiContext, stores.settingsPanelUi),
];

/** A fresh sample world for a page that draws widgets over preview data. */
const createPreviewWorld = (): PreviewWorld => {
  const core = new PreviewCore();

  const Provide = ({ children }: { children: ReactNode }) => (
    <CoreProvider core={core}>{children}</CoreProvider>
  );

  return { core, Provide };
};

const mainStores = (root: MainRoot): ProvidedStore[] => [
  provide(MainRootContext, root),
  provide(MainLiveWidgetsContext, root.liveWidgets),
  provide(DisplaysContext, root.displays),
  provide(CarCatalogueContext, root.carCatalogue),
  provide(LayoutEditorContext, root.layoutEditor),
  provide(LayoutEditorUiContext, root.layoutEditorUi),
  provide(AppUpdateContext, root.appUpdate),
  provide(CompanionAppsContext, root.companionApps),
  provide(VoiceCrewContext, root.voiceCrew),
  provide(StatisticsContext, root.statistics),
  provide(LapAnalysisContext, root.lapAnalysis),
  provide(TwitchAuthContext, root.twitchAuth),
  provide(DeviceInputContext, root.deviceInput),
  provide(BindingsUiContext, root.bindingsUi),
  provide(MainNavigationContext, root.navigation),
  provide(HeaderAppearanceContext, root.headerAppearance),
  provide(AppLinksContext, root.appLinks),
  provide(RemoteDevicesContext, root.remoteDevices),
  provide(FpsDiagnosticsContext, root.fpsDiagnostics),
  provide(DiagnosticsExportContext, root.diagnosticsExport),
  provide(LayoutFilesContext, root.layoutFiles),
  provide(TelemetryInspectorContext, root.telemetryInspector),
  provide(TrackRotationContext, root.trackRotation),
  provide(PreviewWorldContext, createPreviewWorld),
];

const StoresProvider = ({
  stores,
  children,
}: {
  stores: ProvidedStore[];
  children: ReactNode;
}) =>
  stores.reduceRight<ReactNode>(
    (inner, { StoreContext, value }) => (
      <StoreContext.Provider value={value}>{inner}</StoreContext.Provider>
    ),
    children
  );

/**
 * Puts every store of a core under its own context. A preview renders it with
 * its `PreviewCore`, which then answers every core hook below it.
 */
export const CoreProvider = ({
  core,
  children,
}: {
  core: RendererCore;
  children: ReactNode;
}) => {
  const stores = useMemo(() => coreStores(core), [core]);

  return <StoresProvider stores={stores}>{children}</StoresProvider>;
};

/** The two stores both app windows hold — see `AppWindowStores`. */
export const AppWindowProvider = ({
  stores,
  children,
}: {
  stores: AppWindowStores;
  children: ReactNode;
}) => {
  const provided = useMemo(() => appWindowStores(stores), [stores]);

  return <StoresProvider stores={provided}>{children}</StoresProvider>;
};

/**
 * The main window's whole root: the core, the app-window stores and the ones
 * only main builds. An overlay or a remote screen renders no `MainProvider`,
 * so a main-only hook there throws on first render.
 */
export const MainProvider = ({
  root,
  children,
}: {
  root: MainRoot;
  children: ReactNode;
}) => {
  const provided = useMemo(
    () => [...coreStores(root), ...appWindowStores(root), ...mainStores(root)],
    [root]
  );

  return <StoresProvider stores={provided}>{children}</StoresProvider>;
};
