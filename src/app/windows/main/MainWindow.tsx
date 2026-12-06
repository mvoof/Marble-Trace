import { useEffect } from 'react';
import { Layout, ConfigProvider, theme, App as AntdApp } from 'antd';
import { observer } from 'mobx-react-lite';
import { initMainSync } from '@app/sync/main/main-sync';
import { WidgetsPage } from '@pages/widgets/WidgetsPage';
import { LayoutEditor } from '@pages/layouts/LayoutEditor';
import { SettingsPage } from '@pages/settings/SettingsPage';
import { CrewPage } from '@pages/crew/CrewPage';
import { HomePage } from '@pages/home/HomePage';
import { AnalysisPage } from '@pages/analysis/AnalysisPage';
import { CrewLeaveDialog } from '@pages/crew/CrewLeaveDialog';
import { useMainNavigationStore } from '@features/main-navigation/main-navigation-context';
import { useHeaderAppearanceStore } from '@features/header-appearance/header-appearance-context';
import { AppHeader } from './AppHeader/AppHeader';
import { HolidayCursor } from './HolidayCursor';
import { UpdateBanner } from './UpdateBanner/UpdateBanner';
import { SettingsLockBanner } from './SettingsLockBanner/SettingsLockBanner';
import styles from './MainWindow.module.scss';
import { useSimStore } from '@entities/sim/sim-context';
import { useMainRoot } from '@app/roots/main-root-context';
import { useAutoHideScrollbars } from './use-auto-hide-scrollbars';

const { Content } = Layout;

export const MainWindow = observer(() => {
  const simStore = useSimStore();
  const root = useMainRoot();
  const navigation = useMainNavigationStore();
  const appearance = useHeaderAppearanceStore();

  useAutoHideScrollbars();

  useEffect(() => {
    void simStore.startStream();

    return () => {
      void simStore.stopStream();
    };
  }, [simStore]);

  useEffect(() => {
    let cleanup: (() => void) | undefined;
    let isMounted = true;

    const init = async () => {
      const result = await initMainSync(root);

      if (!isMounted) {
        result();
      } else {
        cleanup = result;
      }
    };

    void init();

    return () => {
      isMounted = false;
      cleanup?.();
    };
  }, [root]);

  return (
    <ConfigProvider
      theme={{
        algorithm: theme.darkAlgorithm,
        token: {
          colorBgBase: '#0d0e12',
          colorBgContainer: '#15161a',
          colorBgElevated: '#1d1f25',
          colorPrimary: '#e0e0e0',
          colorTextBase: '#e0e0e0',
          colorTextDescription: '#8b8e98',
          boxShadow: 'none',
          boxShadowSecondary: 'none',
          borderRadius: 4,
          fontFamily:
            "'Exo 2', 'Noto Sans SC', system-ui, Avenir, Helvetica, Arial, sans-serif",
        },
        components: {
          // colorPrimary is near-white, so primary buttons need dark text/icon
          // or the icon blends into the active button background.
          Button: {
            primaryColor: '#15161a',
          },
          // Same for a checked CheckableTag: its fill is colorPrimary.
          Tag: {
            colorTextLightSolid: '#15161a',
          },
          Layout: {
            siderBg: '#111216',
            bodyBg: '#0d0e12',
          },
          Switch: {
            colorPrimary: '#e0e0e0',
            colorPrimaryHover: '#ffffff',
            colorTextQuaternary: '#15161a',
            handleBg: '#5e626d',
          },
          // The mockup's switch: a sunken box, the chosen item raised in it.
          Segmented: {
            itemSelectedBg: '#1c1d22',
            itemSelectedColor: '#e0e0e0',
            itemColor: '#8b8e98',
            itemHoverColor: '#e0e0e0',
            itemHoverBg: 'transparent',
            trackBg: '#0a0b0e',
            trackPadding: 3,
            borderRadius: 8,
            borderRadiusSM: 6,
          },
          Input: {
            colorBgContainer: '#0d0e12',
            colorBorder: '#2a2c32',
            colorTextPlaceholder: '#5e626d',
          },
          InputNumber: {
            colorBgContainer: '#0d0e12',
            colorBorder: '#2a2c32',
          },
          Select: {
            colorBgContainer: '#0d0e12',
            colorBorder: '#2a2c32',
          },
        },
      }}
    >
      <AntdApp style={{ height: '100%' }}>
        <Layout className={styles.layout}>
          <AppHeader />
          {appearance.showGarland && appearance.holidayOptions.cursorTrail && (
            <HolidayCursor />
          )}

          <CrewLeaveDialog
            open={navigation.isAskingToLeave}
            onStay={() => navigation.stay()}
            onLeave={() => navigation.leave()}
          />

          <SettingsLockBanner />

          <UpdateBanner />

          <Content className={styles.content}>
            {navigation.section === 'home' && (
              <div className={styles.scrollContainer} key="home">
                <div
                  className={`${styles.contentInner} ${styles.animateFadeIn}`}
                >
                  <HomePage />
                </div>
              </div>
            )}

            {navigation.section === 'analysis' && (
              <div className={styles.scrollContainer} key="analysis">
                <div
                  className={`${styles.contentInner} ${styles.animateFadeIn}`}
                >
                  <AnalysisPage />
                </div>
              </div>
            )}

            {navigation.section === 'settings' && (
              <div
                className={`${styles.pageContainer} ${styles.animateFadeIn}`}
                key="settings"
              >
                <SettingsPage />
              </div>
            )}

            {navigation.section === 'crew' && (
              <div
                className={`${styles.pageContainer} ${styles.animateFadeIn}`}
                key="crew"
              >
                <CrewPage />
              </div>
            )}

            {navigation.section === 'layouts' && (
              <div
                className={`${styles.sectionContainer} ${styles.animateFadeIn}`}
                key="layouts"
              >
                <LayoutEditor
                  mode={navigation.layoutsMode}
                  onModeChange={(mode) => navigation.setLayoutsMode(mode)}
                />
              </div>
            )}

            {navigation.section === 'widgets' && (
              <div
                className={`${styles.pageContainer} ${styles.animateFadeIn}`}
                key="widgets"
              >
                <WidgetsPage />
              </div>
            )}
          </Content>
        </Layout>
      </AntdApp>
    </ConfigProvider>
  );
});
