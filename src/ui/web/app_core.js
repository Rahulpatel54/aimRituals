(() => {
  let state = null;
  let draftLocal = null;
  let activeSettingsTab = 'graphics';
  let activeLoadoutTab = 'sensitivity';
  let pendingLoadoutTab = null;
  let pendingSettingsTab = null;
  let ioModalMode = 'import';
  let ioEntityKind = 'profile';
  let lastExportSeq = 0;
  let lastUiScale = null;
  let lastProfilesRenderSig = '';
  let lastHistoryRenderSig = '';
  let lastXhairProfilesSig = '';
  let lastXhairPreviewSig = '';
  let lastArenaPreviewSig = '';
  let lastXhairProfileId = null;
  let xhairNameDirty = false;
  let lastProfileSelectedId = null;
  let profileNameDirty = false;
  let routineDraft = null;
  let routineDraftId = null;
  let routineDirty = false;
  let lastRoutinesListSig = '';
  let lastPerfThreadsKey = '';
  let lastUiScaleKey = '';
  let lastPerfGpuKey = '';
  let lastArenaOptionsKey = '';
  let lastKnownResKey = '';
  let lastConvMatrixSig = '';
  let isWebviewHiddenInTraining = false;
  let lastAckedRevealGen = 0;
  let activePerfTipBtn = null;
  let isFlushingCoalesced = false;
  const pendingCoalescedTimers = new Map();
  const pendingCoalescedFns = new Map();
  const catalogCache = {
    games: null,
    modes: null,
    patterns: null,
    settings: Object.create(null),
  };

  function hydrateCatalogs(nextState) {
    if (!nextState) return;
    if (Array.isArray(nextState.games) && nextState.games.length > 0) {
      catalogCache.games = nextState.games;
    } else if (catalogCache.games) {
      nextState.games = catalogCache.games;
    }

    if (nextState.training_setup) {
      const ts = nextState.training_setup;
      if (Array.isArray(ts.modes) && ts.modes.length > 0) {
        catalogCache.modes = ts.modes;
      } else if (catalogCache.modes) {
        ts.modes = catalogCache.modes;
      }
      if (Array.isArray(ts.patterns) && ts.patterns.length > 0) {
        catalogCache.patterns = ts.patterns;
      } else if (catalogCache.patterns) {
        ts.patterns = catalogCache.patterns;
      }
    }

    if (nextState.settings) {
      const s = nextState.settings;
      const listKeys = [
        'resolution_presets',
        'fps_caps',
        'ui_scale_presets',
        'perf_gpu_options',
        'perf_render_scale_presets',
        'crosshair_styles',
        'arena_themes',
        'arena_patterns',
        'arena_enclosures',
        'arena_skies',
        'arena_target_colors',
      ];
      for (const k of listKeys) {
        if (Array.isArray(s[k]) && s[k].length > 0) {
          catalogCache.settings[k] = s[k];
        } else if (catalogCache.settings[k]) {
          s[k] = catalogCache.settings[k];
        }
      }
    }
  }

  function cancelCoalescedIpc() {
    for (const timer of pendingCoalescedTimers.values()) {
      clearTimeout(timer);
    }
    pendingCoalescedTimers.clear();
    pendingCoalescedFns.clear();
  }

  const uiNodes = {
    globalNavTabs: Array.from(document.querySelectorAll('.global-nav-tab')),
    diffBtns: Array.from(document.querySelectorAll('.diff-btn')),
    durBtns: Array.from(document.querySelectorAll('.dur-btn')),
    gridSizeBtns: Array.from(document.querySelectorAll('.grid-size-btn')),
    hpTriggerBtns: Array.from(document.querySelectorAll('.hp-trigger-btn')),
    strafeBobBtns: Array.from(document.querySelectorAll('.strafe-bob-btn')),
    settingsTabBtns: Array.from(document.querySelectorAll('.settings-tab-btn')),
    settingsTabPanels: Array.from(document.querySelectorAll('.settings-tab-panel')),
    fpsModeBtns: Array.from(document.querySelectorAll('.fps-mode-btn')),
    perfMsaaBtns: Array.from(document.querySelectorAll('.perf-msaa-btn')),
    perfMeshBtns: Array.from(document.querySelectorAll('.perf-mesh-btn')),
    perfLightingBtns: Array.from(document.querySelectorAll('.perf-lighting-btn')),
    perfScaleBtns: Array.from(document.querySelectorAll('.perf-scale-btn')),
    perfLatencyBtns: Array.from(document.querySelectorAll('.perf-latency-btn')),
    arenaEncBtns: Array.from(document.querySelectorAll('.arena-enc-btn')),
    targetThemeBtns: Array.from(document.querySelectorAll('.target-theme-btn')),
    swatchBtns: Array.from(document.querySelectorAll('.swatch-btn')),
    convPairBtns: Array.from(document.querySelectorAll('.conv-pair-btn')),
    submenuBackBtns: Array.from(document.querySelectorAll('.submenu-back-btn')),
    profilesArenaCta: document.getElementById('btn-profiles-arena-cta'),
    modeCards: null,
    xhairStyleBtns: null,
  };

  const el = {
    globalTopNav: document.getElementById('global-top-nav'),
    btnTopReturnPause: document.getElementById('btn-top-return-pause'),
    screenMain: document.getElementById('screen-main'),
    screenProfiles: document.getElementById('screen-profiles'),
    screenSetup: document.getElementById('screen-training-setup'),
    screenHistory: document.getElementById('screen-history'),
    screenSettings: document.getElementById('screen-settings'),
    screenPause: document.getElementById('screen-pause'),
    screenResults: document.getElementById('screen-results'),

    pillName: document.getElementById('pill-name'),
    pillSens: document.getElementById('pill-sens'),
    homeCreatorName: document.getElementById('home-creator-name'),
    homeBtnActivePill: document.getElementById('home-btn-active-pill'),
    homePillName: document.getElementById('home-pill-name'),
    homePillSens: document.getElementById('home-pill-sens'),
    heroModeValue: document.getElementById('hero-mode-value'),
    heroMeta: document.getElementById('hero-profile-meta'),
    mainCreatorName: document.getElementById('main-creator-name'),
    homeParityRow: document.getElementById('home-parity-row'),
    btnMainParityJump: document.getElementById('btn-main-parity-jump'),
    btnMainParityIgnore: document.getElementById('btn-main-parity-ignore'),
    mainParityText: document.getElementById('main-parity-text'),

    modesGrid: document.getElementById('modes-grid'),
    setupModeTitle: document.getElementById('setup-mode-title'),
    setupModeCategory: document.getElementById('setup-mode-category'),
    setupModeGuide: document.getElementById('setup-mode-guide'),
    setupModeOptions: document.getElementById('setup-mode-options'),
    optRowCount: document.getElementById('opt-row-count'),
    optCountLabel: document.getElementById('opt-count-label'),
    optCountVal: document.getElementById('opt-count-val'),
    optCountSlider: document.getElementById('opt-count-slider'),
    optRowGridSize: document.getElementById('opt-row-grid-size'),
    optRowGridBox: document.getElementById('opt-row-grid-box'),
    optBoxVal: document.getElementById('opt-box-val'),
    optBoxSlider: document.getElementById('opt-box-slider'),
    optRowHpTrigger: document.getElementById('opt-row-hp-trigger'),
    optRowHpRegen: document.getElementById('opt-row-hp-regen'),
    swHpRegen: document.getElementById('sw-hp-regen'),
    optRowPattern: document.getElementById('opt-row-pattern'),
    optPattern: document.getElementById('opt-pattern'),
    optRowStrafeBob: document.getElementById('opt-row-strafe-bob'),
    setupSizeSlider: document.getElementById('setup-size-slider'),
    setupSizeVal: document.getElementById('setup-size-val'),
    btnSetupBotHead: document.getElementById('btn-setup-bot-head'),
    setupCustomBox: document.getElementById('setup-custom-box'),
    customRowSpeed: document.getElementById('custom-row-speed'),
    customRowAngle: document.getElementById('custom-row-angle'),
    customRowTtk: document.getElementById('custom-row-ttk'),
    customRowLifetime: document.getElementById('custom-row-lifetime'),
    customSpeed: document.getElementById('custom-speed'),
    customAngle: document.getElementById('custom-angle'),
    customTtk: document.getElementById('custom-ttk'),
    customLifetime: document.getElementById('custom-lifetime'),
    setupProfileSummary: document.getElementById('setup-profile-summary'),

    profilesCount: document.getElementById('profiles-count'),
    profileList: document.getElementById('profile-list'),
    btnProfileCopy: document.getElementById('btn-profile-copy'),
    btnProfileDelete: document.getElementById('btn-profile-delete'),

    inputName: document.getElementById('input-profile-name'),
    selectGame: document.getElementById('select-game-preset'),
    inputDpi: document.getElementById('input-profile-dpi'),
    profCm360: document.getElementById('prof-cm360'),
    profEdpi: document.getElementById('prof-edpi'),
    btnProfilesArenaCta: document.getElementById('btn-profiles-arena-cta'),
    sensTitle: document.getElementById('sens-title'),
    sensSubtitle: document.getElementById('sens-subtitle'),
    inputSensNum: document.getElementById('input-sens-num'),
    inputSensSlider: document.getElementById('input-sens-slider'),
    sliderMinLabel: document.getElementById('slider-min-label'),
    sliderMidLabel: document.getElementById('slider-mid-label'),
    sliderMaxLabel: document.getElementById('slider-max-label'),

    teleBanner: document.getElementById('telemetry-banner'),
    valoImportBar: document.getElementById('valo-import-bar'),
    btnImportValoCfg: document.getElementById('btn-import-valorant-cfg'),
    profilesParityBox: document.getElementById('profiles-parity-box'),
    profilesParityBadge: document.getElementById('profiles-parity-badge'),
    profilesParityList: document.getElementById('profiles-parity-list'),
    btnProfilesParityReset: document.getElementById('btn-profiles-parity-reset'),
    btnProfilesParityIgnoreAll: document.getElementById('btn-profiles-parity-ignoreall'),
    btnProfilesParityFixAll: document.getElementById('btn-profiles-parity-fixall'),
    profilesStatus: document.getElementById('profiles-status'),
    btnApplyActive: document.getElementById('btn-apply-active'),
    tabProfilesEditor: document.getElementById('tab-profiles-editor'),
    tabLoadoutCrosshair: document.getElementById('tab-loadout-crosshair'),
    tabLoadoutArena: document.getElementById('tab-loadout-arena'),
    tabProfilesConverter: document.getElementById('tab-profiles-converter'),
    loadoutProfilesWorkspace: document.getElementById('loadout-profiles-workspace'),
    loadoutProfilesSidebar: document.getElementById('loadout-profiles-sidebar'),
    loadoutCrosshairView: document.getElementById('loadout-crosshair-view'),
    loadoutArenaView: document.getElementById('loadout-arena-view'),
    profilesEditorView: document.getElementById('profiles-editor-view'),
    profilesConverterView: document.getElementById('profiles-converter-view'),
    btnConvSwap: document.getElementById('btn-conv-swap'),
    convSrcGame: document.getElementById('conv-src-game'),
    convDstGame: document.getElementById('conv-dst-game'),
    convSrcSens: document.getElementById('conv-src-sens'),
    convSrcDpi: document.getElementById('conv-src-dpi'),
    convDstDpi: document.getElementById('conv-dst-dpi'),
    convDstTitle: document.getElementById('conv-dst-title'),
    convDstSens: document.getElementById('conv-dst-sens'),
    btnConvCopy: document.getElementById('btn-conv-copy'),
    convCm360: document.getElementById('conv-cm360'),
    convEdpi: document.getElementById('conv-edpi'),
    convPace: document.getElementById('conv-pace'),
    convNote: document.getElementById('conv-note'),
    convWarn: document.getElementById('conv-warn'),
    convMatrixGrid: document.getElementById('conv-matrix-grid'),
    convStatus: document.getElementById('conv-status'),
    btnConvLoadDraft: document.getElementById('btn-conv-load-draft'),
    btnConvCreateProfile: document.getElementById('btn-conv-create-profile'),

    pauseProgress: document.getElementById('pause-progress'),
    pauseTelemetry: document.getElementById('pause-telemetry'),

    resultsTitle: document.getElementById('results-title'),
    resultsProfileBadge: document.getElementById('results-profile-badge'),
    resScore: document.getElementById('res-score'),
    resDurationNote: document.getElementById('res-duration-note'),
    resAccLabel: document.getElementById('res-acc-label'),
    resAcc: document.getElementById('res-acc'),
    resAccSub: document.getElementById('res-acc-sub'),
    resHitsLabel: document.getElementById('res-hits-label'),
    resHits: document.getElementById('res-hits'),
    resHitsSub: document.getElementById('res-hits-sub'),
    resRtLabel: document.getElementById('res-rt-label'),
    resRt: document.getElementById('res-rt'),
    resRtSub: document.getElementById('res-rt-sub'),
    resBreakdownTitle: document.getElementById('res-breakdown-title'),
    resTpsBadge: document.getElementById('res-tps-badge'),
    resModeSubgrid: document.getElementById('res-mode-subgrid'),
    resPbBadge: document.getElementById('res-pb-badge'),
    resPbSummary: document.getElementById('res-pb-summary'),
    resDeltaRow: document.getElementById('res-delta-row'),
    resTrendSvg: document.getElementById('res-trend-svg'),
    resSaveNote: document.getElementById('res-save-note'),
    resultsBottomGrid: document.getElementById('results-bottom-grid'),
    resRoutineSection: document.getElementById('res-routine-section'),
    resRoutineMeta: document.getElementById('res-routine-meta'),
    resRoutineSteps: document.getElementById('res-routine-steps'),

    tabSetupSingle: document.getElementById('tab-setup-single'),
    tabSetupRoutines: document.getElementById('tab-setup-routines'),
    setupSingleView: document.getElementById('setup-single-view'),
    setupRoutinesView: document.getElementById('setup-routines-view'),
    routinesCount: document.getElementById('routines-count'),
    routineList: document.getElementById('routine-list'),
    btnRoutineCopy: document.getElementById('btn-routine-copy'),
    btnRoutineDelete: document.getElementById('btn-routine-delete'),
    inputRoutineName: document.getElementById('input-routine-name'),
    inputRoutineDesc: document.getElementById('input-routine-desc'),
    routineDirtyPill: document.getElementById('routine-dirty-pill'),
    routineTotalDur: document.getElementById('routine-total-dur'),
    btnRoutineAddStep: document.getElementById('btn-routine-add-step'),
    routineStepsList: document.getElementById('routine-steps-list'),
    routineStatus: document.getElementById('routine-status'),
    btnRoutineSave: document.getElementById('btn-routine-save'),
    btnRoutineStart: document.getElementById('btn-routine-start'),
    pauseRoutineBanner: document.getElementById('pause-routine-banner'),

    histFilterMode: document.getElementById('hist-filter-mode'),
    histFilterProfile: document.getElementById('hist-filter-profile'),
    histCountPill: document.getElementById('hist-count-pill'),
    histPbStrip: document.getElementById('hist-pb-strip'),
    histTrendSummary: document.getElementById('hist-trend-summary'),
    histTrendSvg: document.getElementById('hist-trend-svg'),
    histTableBody: document.getElementById('hist-table-body'),
    histEmptyNote: document.getElementById('hist-empty-note'),

    diagGpuLabel: document.getElementById('diag-gpu-label'),
    diagFpsSvg: document.getElementById('diag-fps-svg'),
    diagFps: document.getElementById('diag-fps'),
    diagAvgFps: document.getElementById('diag-avg-fps'),
    diagFrameMs: document.getElementById('diag-frame-ms'),
    diagInputMs: document.getElementById('diag-input-ms'),
    diagRam: document.getElementById('diag-ram'),

    profileIoModal: document.getElementById('profile-io-modal'),
    profileIoKicker: document.getElementById('profile-io-kicker'),
    profileIoTitle: document.getElementById('profile-io-title'),
    profileIoDesc: document.getElementById('profile-io-desc'),
    profileIoTextarea: document.getElementById('profile-io-textarea'),
    profileIoFeedback: document.getElementById('profile-io-feedback'),
    btnProfileIoBrowse: document.getElementById('btn-profile-io-browse'),
    btnProfileIoCopy: document.getElementById('btn-profile-io-copy'),
    btnProfileIoSubmit: document.getElementById('btn-profile-io-submit'),
    inputProfileFile: document.getElementById('input-profile-file'),

    settingsAlert: document.getElementById('settings-alert-banner'),
    setResolution: document.getElementById('set-resolution'),
    setFpsCap: document.getElementById('set-fps-cap'),
    setUiScale: document.getElementById('set-ui-scale'),
    swFullscreen: document.getElementById('sw-fullscreen'),
    swVsync: document.getElementById('sw-vsync'),
    chipFpsMinMax: document.getElementById('chip-fps-minmax'),
    swFpsMinMax: document.getElementById('sw-fps-minmax'),
    chipFpsFrameMs: document.getElementById('chip-fps-framems'),
    swFpsFrameMs: document.getElementById('sw-fps-framems'),
    chipFpsInputMs: document.getElementById('chip-fps-inputms'),
    swFpsInputMs: document.getElementById('sw-fps-inputms'),
    chipFpsCpu: document.getElementById('chip-fps-cpu'),
    swFpsCpu: document.getElementById('sw-fps-cpu'),
    chipFpsRam: document.getElementById('chip-fps-ram'),
    swFpsRam: document.getElementById('sw-fps-ram'),
    chipFpsGpu: document.getElementById('chip-fps-gpu'),
    swFpsGpu: document.getElementById('sw-fps-gpu'),
    perfHwCores: document.getElementById('perf-hw-cores'),
    perfHwThreads: document.getElementById('perf-hw-threads'),
    perfHwGpu: document.getElementById('perf-hw-gpu'),
    perfParityBox: document.getElementById('perf-parity-box'),
    perfParityBadge: document.getElementById('perf-parity-badge'),
    perfParityList: document.getElementById('perf-parity-list'),
    btnPerfParityReset: document.getElementById('btn-perf-parity-reset'),
    btnPerfParityIgnoreAll: document.getElementById('btn-perf-parity-ignoreall'),
    btnPerfParityFixAll: document.getElementById('btn-perf-parity-fixall'),
    btnPerfPresetPotato: document.getElementById('btn-perf-preset-potato'),
    btnPerfPresetLow: document.getElementById('btn-perf-preset-low'),
    btnPerfPresetMedium: document.getElementById('btn-perf-preset-medium'),
    btnPerfPresetHigh: document.getElementById('btn-perf-preset-high'),
    btnPerfPresetUltra: document.getElementById('btn-perf-preset-ultra'),
    perfRestartBanner: document.getElementById('perf-restart-banner'),
    perfRestartDesc: document.getElementById('perf-restart-desc'),
    btnPerfRestart: document.getElementById('btn-perf-restart'),
    perfInfoTooltip: document.getElementById('perf-info-tooltip'),
    perfTipTitle: document.getElementById('perf-tip-title'),
    perfTipImpact: document.getElementById('perf-tip-impact'),
    perfTipBody: document.getElementById('perf-tip-body'),
    perfTipCost: document.getElementById('perf-tip-cost'),
    perfTipApply: document.getElementById('perf-tip-apply'),
    swPerfBgCap: document.getElementById('sw-perf-bg-cap'),
    swPerfWebviewLow: document.getElementById('sw-perf-webview-low'),
    swPerfTelemetry: document.getElementById('sw-perf-telemetry'),
    setPerfGpu: document.getElementById('set-perf-gpu'),
    swPerfMt: document.getElementById('sw-perf-mt'),
    setPerfThreads: document.getElementById('set-perf-threads'),
    swAudioMuted: document.getElementById('sw-audio-muted'),
    swSpawnCue: document.getElementById('sw-spawn-cue'),
    swAudioUiSfx: document.getElementById('sw-audio-ui-sfx'),
    setAudioMaster: document.getElementById('set-audio-master'),
    valAudioMaster: document.getElementById('val-audio-master'),
    setAudioHit: document.getElementById('set-audio-hit'),
    valAudioHit: document.getElementById('val-audio-hit'),
    setAudioMiss: document.getElementById('set-audio-miss'),
    valAudioMiss: document.getElementById('val-audio-miss'),
    setAudioSpawn: document.getElementById('set-audio-spawn'),
    valAudioSpawn: document.getElementById('val-audio-spawn'),
    setAudioUiSfx: document.getElementById('set-audio-ui-sfx'),
    valAudioUiSfx: document.getElementById('val-audio-ui-sfx'),
    swCleanMode: document.getElementById('sw-clean-mode'),
    swSessionPill: document.getElementById('sw-session-pill'),
    swXhairVisible: document.getElementById('sw-xhair-visible'),
    swGateLmb: document.getElementById('sw-gate-lmb'),
    swResumeCountdown: document.getElementById('sw-resume-countdown'),
    swVmVisible: document.getElementById('sw-vm-visible'),
    btnVmRight: document.getElementById('btn-vm-right'),
    btnVmLeft: document.getElementById('btn-vm-left'),
    setArenaTheme: document.getElementById('set-arena-theme'),
    setArenaPattern: document.getElementById('set-arena-pattern'),
    setArenaSky: document.getElementById('set-arena-sky'),
    arenaPreviewCanvas: document.getElementById('arena-preview-canvas'),
    arenaPreviewMeta: document.getElementById('arena-preview-meta'),
    arenaPreviewTargetPill: document.getElementById('arena-preview-target-pill'),
    selectXhairProfile: document.getElementById('select-xhair-profile'),
    inputXhairName: document.getElementById('input-xhair-name'),
    btnXhairDelete: document.getElementById('btn-xhair-delete'),
    xhairPreviewCanvas: document.getElementById('xhair-preview-canvas'),
    setXhairStyles: document.getElementById('set-xhair-styles'),
    setXhairColor: document.getElementById('set-xhair-color'),
    valXhairHex: document.getElementById('val-xhair-hex'),
    swXhairDot: document.getElementById('sw-xhair-dot'),
    swXhairOutline: document.getElementById('sw-xhair-outline'),
    setXhairLen: document.getElementById('set-xhair-len'),
    valXhairLen: document.getElementById('val-xhair-len'),
    setXhairThick: document.getElementById('set-xhair-thick'),
    valXhairThick: document.getElementById('val-xhair-thick'),
    setXhairGap: document.getElementById('set-xhair-gap'),
    valXhairGap: document.getElementById('val-xhair-gap'),
    setXhairDotSize: document.getElementById('set-xhair-dot-size'),
    valXhairDotSize: document.getElementById('val-xhair-dot-size'),
    setXhairOutThick: document.getElementById('set-xhair-out-thick'),
    valXhairOutThick: document.getElementById('val-xhair-out-thick'),
    setXhairOpacity: document.getElementById('set-xhair-opacity'),
    valXhairOpacity: document.getElementById('val-xhair-opacity'),
    aboutCreator: document.getElementById('about-creator'),
    aboutVersion: document.getElementById('about-version'),
    aboutDataDir: document.getElementById('about-data-dir'),
    mainCrashBanner: document.getElementById('main-crash-banner'),
    mainCrashText: document.getElementById('main-crash-text'),
    aboutCrashNotice: document.getElementById('about-crash-notice'),
    aboutStatus: document.getElementById('about-status'),
  };

  function setSwitchState(btn, isOn) {
    if (!btn) return;
    const on = !!isOn;
    btn.classList.toggle('is-on', on);
    btn.setAttribute('aria-checked', on ? 'true' : 'false');
    const lbl = btn.querySelector('.toggle-label');
    if (lbl) lbl.textContent = on ? 'ON' : 'OFF';
  }

  function flushCoalescedIpc() {
    if (isFlushingCoalesced || pendingCoalescedTimers.size === 0) return;
    isFlushingCoalesced = true;
    try {
      for (const [key, timer] of pendingCoalescedTimers) {
        clearTimeout(timer);
        const fn = pendingCoalescedFns.get(key);
        if (fn) fn();
      }
      pendingCoalescedTimers.clear();
      pendingCoalescedFns.clear();
    } finally {
      isFlushingCoalesced = false;
    }
  }

  function postIpc(payload) {
    if (!isFlushingCoalesced) {
      flushCoalescedIpc();
    }
    if (window.ipc && typeof window.ipc.postMessage === 'function') {
      window.ipc.postMessage(JSON.stringify(payload));
    }
  }

  function playUiSfx(kind) {
    if (window.ipc && typeof window.ipc.postMessage === 'function') {
      window.ipc.postMessage(JSON.stringify({ type: 'play_ui_sfx', kind }));
    }
  }

  function postIpcCoalesced(key, fn, delayMs = 33) {
    pendingCoalescedFns.set(key, fn);
    if (pendingCoalescedTimers.has(key)) return;
    pendingCoalescedTimers.set(key, setTimeout(() => {
      pendingCoalescedTimers.delete(key);
      const run = pendingCoalescedFns.get(key);
      pendingCoalescedFns.delete(key);
      if (run) {
        isFlushingCoalesced = true;
        try {
          run();
        } finally {
          isFlushingCoalesced = false;
        }
      }
    }, delayMs));
  }

  function setRangeFill(slider) {
    const min = parseFloat(slider.min) || 0;
    const max = parseFloat(slider.max) || 100;
    const val = parseFloat(slider.value) || min;
    const clamped = Math.min(Math.max(val, min), max);
    const pct = max > min ? ((clamped - min) / (max - min)) * 100 : 0;
    slider.style.setProperty('--pct', pct.toFixed(2) + '%');
  }

  function updateSliderTrackFill() {
    setRangeFill(el.inputSensSlider);
  }

  function formatClock(secsRaw) {
    const secs = Math.max(0, Math.ceil(secsRaw || 0));
    const m = Math.floor(secs / 60);
    const s = secs % 60;
    return `${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`;
  }

  function formatCleanFloat(value, maxDecimals = 5) {
    if (!Number.isFinite(value)) return '0';
    return Number(Number(value).toFixed(maxDecimals)).toString();
  }

  function formatSensSummary(a) {
    if (a.use_direct_cm360 || a.game_id === 'GenericCm360') {
      return `${formatCleanFloat(a.cm_360, 2)} cm/360`;
    }
    const cmText = Number.isFinite(a.cm_360) ? ` (${a.cm_360.toFixed(1)} cm)` : '';
    return `Sens ${formatCleanFloat(a.game_sensitivity, 5)}${cmText}`;
  }
