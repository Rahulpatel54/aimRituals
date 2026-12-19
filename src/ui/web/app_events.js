  // ==================== EVENT LISTENERS ====================
  function navigateTopScreen(nav) {
    if (!state || state.opened_from_pause) return;
    if (nav === 'main_menu') postIpc({ type: 'back_to_menu' });
    else if (nav === 'training_setup') postIpc({ type: 'open_training_setup' });
    else if (nav === 'profiles') postIpc({ type: 'open_profiles' });
    else if (nav === 'history') postIpc({ type: 'open_history' });
    else if (nav === 'settings') postIpc({ type: 'open_settings' });
  }

  const btnBrandHome = document.getElementById('btn-brand-home');
  if (btnBrandHome) btnBrandHome.addEventListener('click', () => navigateTopScreen('main_menu'));
  uiNodes.globalNavTabs.forEach((btn) => {
    btn.addEventListener('click', () => navigateTopScreen(btn.getAttribute('data-nav')));
  });
  if (el.btnTopReturnPause) {
    el.btnTopReturnPause.addEventListener('click', () => postIpc({ type: 'back_from_screen' }));
  }

  uiNodes.submenuBackBtns.forEach((btn) => {
    btn.addEventListener('click', () => postIpc({ type: 'back_from_screen' }));
  });

  document.getElementById('btn-active-pill').addEventListener('click', () => {
    pendingLoadoutTab = 'sensitivity';
    postIpc({ type: 'open_profiles' });
  });
  document.getElementById('btn-enter-arena').addEventListener('click', () => postIpc({ type: 'start_arena' }));
  document.getElementById('nav-quit').addEventListener('click', () => postIpc({ type: 'quit' }));
  document.getElementById('btn-main-crash-logs').addEventListener('click', () => postIpc({ type: 'open_logs_folder' }));
  document.getElementById('btn-main-crash-dismiss').addEventListener('click', () => postIpc({ type: 'dismiss_crash_notice' }));
  document.getElementById('btn-about-open-logs').addEventListener('click', () => postIpc({ type: 'open_logs_folder' }));
  document.getElementById('btn-about-copy-sysinfo').addEventListener('click', () => postIpc({ type: 'copy_system_info' }));

  if (el.homeBtnActivePill) {
    el.homeBtnActivePill.addEventListener('click', () => {
      pendingLoadoutTab = 'sensitivity';
      postIpc({ type: 'open_profiles' });
    });
  }
  const navQuickStart = document.getElementById('nav-quick-start');
  if (navQuickStart) navQuickStart.addEventListener('click', () => postIpc({ type: 'start_arena' }));
  const navTrain = document.getElementById('nav-train');
  if (navTrain) navTrain.addEventListener('click', () => postIpc({ type: 'open_training_setup' }));
  const navProfiles = document.getElementById('nav-profiles');
  if (navProfiles) {
    navProfiles.addEventListener('click', () => {
      pendingLoadoutTab = 'sensitivity';
      postIpc({ type: 'open_profiles' });
    });
  }
  const navHistory = document.getElementById('nav-history');
  if (navHistory) navHistory.addEventListener('click', () => postIpc({ type: 'open_history' }));
  const navSettings = document.getElementById('nav-settings');
  if (navSettings) navSettings.addEventListener('click', () => postIpc({ type: 'open_settings' }));
  const homeNavQuit = document.getElementById('home-nav-quit');
  if (homeNavQuit) homeNavQuit.addEventListener('click', () => postIpc({ type: 'quit' }));

  const btnMainQuickRoutine = document.getElementById('btn-main-quick-routine');
  if (btnMainQuickRoutine) btnMainQuickRoutine.addEventListener('click', () => postIpc({ type: 'start_routine', id: null }));
  if (el.btnMainParityJump) {
    el.btnMainParityJump.addEventListener('click', () => {
      pendingSettingsTab = 'performance';
      postIpc({ type: 'open_settings' });
    });
  }
  if (el.btnMainParityIgnore) {
    el.btnMainParityIgnore.addEventListener('click', () => postIpc({ type: 'dismiss_parity_issue', key: 'all' }));
  }

  function applyOptimisticSettings(patch, tabHint) {
    if (state && state.settings) {
      Object.assign(state.settings, patch);
      if ('ui_scale_percent' in patch) {
        applyUiScale(state.settings.ui_scale_percent);
      }
      const patchKeys = Object.keys(patch);
      if (tabHint) {
        if (state.screen === 'settings') renderSettingsTabContent(state, tabHint);
      } else if (patchKeys.some((k) => k.startsWith('crosshair_') || k === 'hud_visible')) {
        if (state.screen === 'profiles') renderCrosshairControls(state.settings);
        else renderCrosshairPreview(state.settings);
      } else if (patchKeys.some((k) => k.startsWith('arena_'))) {
        renderArenaControls(state.settings);
      } else if (state.screen === 'settings') {
        renderSettingsTabContent(state, activeSettingsTab);
      }
    }
    updateSettings(patch);
  }

  const btnAboutSupport = document.getElementById('btn-about-support');
  if (btnAboutSupport) {
    btnAboutSupport.addEventListener('click', () => postIpc({ type: 'open_support_link' }));
  }
  document.getElementById('btn-xhair-high-contrast').addEventListener('click', () => {
    applyOptimisticSettings({
      crosshair_style: 'cross',
      crosshair_color: '#FFFFFF',
      crosshair_length_px: 8,
      crosshair_thickness_px: 3,
      crosshair_gap_px: 4,
      crosshair_dot_size_px: 3,
      crosshair_show_center_dot: true,
      crosshair_outline_enabled: true,
      crosshair_outline_thickness_px: 3,
      crosshair_opacity: 1.0,
    });
  });

  // Training Setup & Routines screen
  document.getElementById('btn-setup-start').addEventListener('click', () => postIpc({ type: 'start_arena' }));
  el.tabSetupSingle.addEventListener('click', () => {
    if (state && state.training_setup) {
      state.training_setup.routines_tab = false;
      renderTrainingSetup(state);
    }
    postIpc({ type: 'set_training_setup_tab', routines: false });
  });
  el.tabSetupRoutines.addEventListener('click', () => {
    if (state && state.training_setup) {
      state.training_setup.routines_tab = true;
      renderTrainingSetup(state);
    }
    postIpc({ type: 'set_training_setup_tab', routines: true });
  });
  el.routineList.addEventListener('click', (e) => {
    const item = e.target.closest('.profile-item');
    if (item && item.dataset.id) {
      routineDirty = false;
      syncRoutineDirtyUi();
      postIpc({ type: 'select_routine', id: item.dataset.id });
    }
  });
  document.getElementById('btn-routine-new').addEventListener('click', () => {
    routineDirty = false;
    syncRoutineDirtyUi();
    postIpc({ type: 'create_routine' });
  });
  el.btnRoutineCopy.addEventListener('click', () => {
    if (state && state.training_setup && state.training_setup.active_routine_id) {
      routineDirty = false;
      syncRoutineDirtyUi();
      postIpc({ type: 'duplicate_routine', id: state.training_setup.active_routine_id });
    }
  });
  el.btnRoutineDelete.addEventListener('click', () => {
    if (state && state.training_setup && state.training_setup.active_routine_id) {
      routineDirty = false;
      syncRoutineDirtyUi();
      postIpc({ type: 'delete_routine', id: state.training_setup.active_routine_id });
    }
  });
  document.getElementById('btn-routine-import').addEventListener('click', () => openProfileIoModal('import', null, 'routine'));
  document.getElementById('btn-routine-export').addEventListener('click', () => {
    const id = state && state.training_setup && state.training_setup.active_routine_id;
    if (id) postIpc({ type: 'export_routine_json', id });
  });
  el.inputRoutineName.addEventListener('input', () => {
    if (routineDraft) {
      routineDraft.name = el.inputRoutineName.value;
      markRoutineDirty();
    }
  });
  el.inputRoutineDesc.addEventListener('input', () => {
    if (routineDraft) {
      routineDraft.description = el.inputRoutineDesc.value;
      markRoutineDirty();
    }
  });
  el.btnRoutineAddStep.addEventListener('click', () => {
    if (!routineDraft || !state || !state.training_setup) return;
    if ((routineDraft.steps || []).length >= 20) return;
    routineDraft.steps.push({
      mode: state.training_setup.mode || 'StaticClicking',
      difficulty: state.training_setup.difficulty || 'Medium',
      duration_secs: 45,
      target_size_scale: 1.0,
      valorant_bot_head_scale: Boolean(state.training_setup.valorant_bot_head_scale),
      custom_params: null,
    });
    markRoutineDirty();
    renderRoutineStepsEditor(state.training_setup);
  });
  el.btnRoutineSave.addEventListener('click', () => {
    const payload = buildRoutineDraftPayload();
    if (!payload) return;
    routineDirty = false;
    syncRoutineDirtyUi();
    postIpc({ type: 'save_routine', routine: payload });
  });
  el.btnRoutineStart.addEventListener('click', () => {
    const payload = buildRoutineDraftPayload();
    if (payload && routineDirty) {
      routineDirty = false;
      syncRoutineDirtyUi();
      postIpc({ type: 'save_routine', routine: payload });
    }
    postIpc({
      type: 'start_routine',
      id: payload ? payload.id : null,
    });
  });
  document.querySelectorAll('.diff-btn').forEach((btn) => {
    btn.addEventListener('click', () => {
      const diff = btn.getAttribute('data-diff');
      emitTrainingSetup({ difficulty: diff, custom_params: null });
      if (state && state.training_setup && diff) {
        const ts = state.training_setup;
        ts.difficulty = diff;
        ts.difficulty_label = diff;
        const info = Array.isArray(ts.modes) ? ts.modes.find((m) => m.id === ts.mode) : null;
        const tierKey = diff === 'Easy' ? 'easy_params' : diff === 'Hard' ? 'hard_params' : 'medium_params';
        if (info && info[tierKey] && diff !== 'Custom') {
          ts.custom_params = { ...info[tierKey] };
          ts.effective_params = { ...info[tierKey] };
        }
        renderTrainingSetup(state);
      }
    });
  });
  document.querySelectorAll('.dur-btn').forEach((btn) => {
    btn.addEventListener('click', () => {
      const dur = parseFloat(btn.getAttribute('data-dur'));
      emitTrainingSetup({ duration_secs: dur });
      if (state && state.training_setup && Number.isFinite(dur)) {
        state.training_setup.duration_secs = dur;
        renderTrainingSetup(state);
      }
    });
  });
  el.modesGrid.addEventListener('click', (e) => {
    const card = e.target.closest('.mode-card');
    if (card) {
      const mode = card.getAttribute('data-mode');
      if (mode) {
        emitTrainingSetup({ mode, custom_params: null });
        if (state && state.training_setup) {
          const ts = state.training_setup;
          ts.mode = mode;
          const info = Array.isArray(ts.modes) ? ts.modes.find((m) => m.id === mode) : null;
          if (info) {
            ts.mode_name = info.display_name;
            const tierKey = ts.difficulty === 'Easy'
              ? 'easy_params'
              : ts.difficulty === 'Hard'
                ? 'hard_params'
                : 'medium_params';
            if (info[tierKey]) {
              ts.custom_params = { ...info[tierKey] };
              ts.effective_params = { ...info[tierKey] };
            }
          }
          renderTrainingSetup(state);
        }
      }
    }
  });
  el.profileList.addEventListener('click', (e) => {
    const item = e.target.closest('.profile-item');
    if (item && item.dataset.id) {
      profileNameDirty = false;
      if (state) {
        state.selected_id = item.dataset.id;
        renderProfileList(state);
      }
      postIpc({ type: 'select_profile', id: item.dataset.id });
    }
  });
  el.setXhairStyles.addEventListener('click', (e) => {
    const btn = e.target.closest('.xhair-style-btn');
    if (btn) {
      const styleId = btn.getAttribute('data-style');
      if (styleId) applyOptimisticSettings({ crosshair_style: styleId });
    }
  });

  if (el.btnSetupBotHead) {
    el.btnSetupBotHead.addEventListener('click', () => {
      const cur = Boolean(state && state.training_setup && state.training_setup.valorant_bot_head_scale);
      const next = !cur;
      playUiSfx(next ? 'toggle_on' : 'toggle_off');
      emitTrainingSetup({ valorant_bot_head_scale: next });
      if (state && state.training_setup) {
        state.training_setup.valorant_bot_head_scale = next;
        renderTrainingSetup(state);
      }
    });
  }
  el.setupSizeSlider.addEventListener('input', () => {
    const val = parseFloat(el.setupSizeSlider.value);
    el.setupSizeVal.textContent = `${val.toFixed(2)}x`;
    setRangeFill(el.setupSizeSlider);
    if (el.btnSetupBotHead) {
      el.btnSetupBotHead.classList.remove('is-active');
      el.btnSetupBotHead.setAttribute('aria-pressed', 'false');
    }
    if (state && state.training_setup) {
      state.training_setup.target_size_scale = val;
      state.training_setup.valorant_bot_head_scale = false;
    }
    postIpcCoalesced('setup:size', () => emitTrainingSetup({ target_size_scale: val, valorant_bot_head_scale: false }), 33);
  });
  el.setupSizeSlider.addEventListener('change', flushCoalescedIpc);
  el.optCountSlider.addEventListener('input', () => {
    const cnt = parseInt(el.optCountSlider.value, 10);
    el.optCountVal.textContent = String(cnt);
    setRangeFill(el.optCountSlider);
    postIpcCoalesced('setup:count', () => updateModeOption({ target_count: cnt }), 33);
  });
  el.optCountSlider.addEventListener('change', flushCoalescedIpc);
  document.querySelectorAll('.grid-size-btn').forEach((btn) => {
    btn.addEventListener('click', () => {
      updateModeOption({ grid_size: parseInt(btn.getAttribute('data-grid'), 10) });
    });
  });
  el.optBoxSlider.addEventListener('input', () => {
    const box = parseFloat(el.optBoxSlider.value);
    el.optBoxVal.textContent = `${box.toFixed(1)} m`;
    setRangeFill(el.optBoxSlider);
    postIpcCoalesced('setup:box', () => updateModeOption({ grid_box_size: box }), 33);
  });
  el.optBoxSlider.addEventListener('change', flushCoalescedIpc);
  document.querySelectorAll('.hp-trigger-btn').forEach((btn) => {
    btn.addEventListener('click', () => {
      updateModeOption({ hp_hold_to_fire: btn.getAttribute('data-hold') === 'true' });
    });
  });
  el.swHpRegen.addEventListener('click', () => {
    const next = !(state && state.training_setup && state.training_setup.effective_params && state.training_setup.effective_params.hp_regen_enabled);
    playUiSfx(next ? 'toggle_on' : 'toggle_off');
    updateModeOption({ hp_regen_enabled: next });
  });
  el.optPattern.addEventListener('change', () => {
    updateModeOption({ tracking_pattern: el.optPattern.value });
  });
  document.querySelectorAll('.strafe-bob-btn').forEach((btn) => {
    btn.addEventListener('click', () => {
      updateModeOption({ strafe_vertical_bob: parseFloat(btn.getAttribute('data-bob')) });
    });
  });
  [el.customSpeed, el.customAngle, el.customTtk, el.customLifetime].forEach((input) => {
    input.addEventListener('change', () => emitTrainingSetup({ difficulty: 'Custom' }));
  });

  // Profiles screen
  function readProfileFieldsForSubmit() {
    const isDirect = draftLocal.use_direct_cm360 || draftLocal.game_id === 'GenericCm360';
    const rawNum = parseFloat(el.inputSensNum.value);
    const validNum = Number.isFinite(rawNum) ? rawNum : 0.0;
    const rawDpi = el.inputDpi ? parseInt(el.inputDpi.value, 10) : draftLocal.dpi;
    const validDpi = Number.isFinite(rawDpi) && rawDpi > 0 ? rawDpi : (draftLocal.dpi || 800);
    const validFov = draftLocal.horizontal_fov || 103.0;
    return {
      id: draftLocal.id,
      name: el.inputName.value,
      game_id: draftLocal.game_id,
      game_sensitivity: isDirect ? draftLocal.game_sensitivity : validNum,
      cm_360: isDirect ? validNum : draftLocal.cm_360,
      dpi: validDpi,
      horizontal_fov: validFov,
      use_direct_cm360: isDirect,
    };
  }

  document.getElementById('btn-profiles-arena-cta').addEventListener('click', () => {
    if (!draftLocal) {
      postIpc({ type: 'start_arena' });
      return;
    }
    postIpc({
      type: 'apply_and_continue_profile',
      ...readProfileFieldsForSubmit(),
    });
  });
  if (el.btnImportValoCfg) {
    el.btnImportValoCfg.addEventListener('click', () => postIpc({ type: 'import_local_valorant_config' }));
  }
  document.getElementById('btn-profile-new').addEventListener('click', () => {
    profileNameDirty = false;
    postIpc({ type: 'create_profile' });
  });
  el.btnProfileCopy.addEventListener('click', () => {
    if (state && state.selected_id) {
      profileNameDirty = false;
      postIpc({ type: 'duplicate_profile', id: state.selected_id });
    }
  });
  el.btnProfileDelete.addEventListener('click', () => {
    if (state && state.selected_id) {
      profileNameDirty = false;
      postIpc({ type: 'delete_profile', id: state.selected_id });
    }
  });

  el.inputName.addEventListener('input', () => {
    profileNameDirty = true;
    postIpcCoalesced('profile:draft', emitDraftUpdate, 45);
  });
  el.inputName.addEventListener('change', flushCoalescedIpc);
  el.inputName.addEventListener('blur', () => {
    flushCoalescedIpc();
    profileNameDirty = false;
  });

  el.selectGame.addEventListener('change', () => {
    if (!draftLocal || !state) return;
    const game = state.games.find(g => g.id === el.selectGame.value);
    if (!game) return;
    const rawDpi = el.inputDpi ? parseInt(el.inputDpi.value, 10) : draftLocal.dpi;
    const validDpi = Number.isFinite(rawDpi) && rawDpi > 0 ? rawDpi : (draftLocal.dpi || 800);
    draftLocal.game_id = game.id;
    draftLocal.game_sensitivity = game.default_sensitivity;
    draftLocal.use_direct_cm360 = game.is_direct_cm360;
    postIpc({
      type: 'update_profile_draft',
      id: draftLocal.id,
      name: el.inputName.value,
      game_id: game.id,
      game_sensitivity: game.default_sensitivity,
      cm_360: draftLocal.cm_360,
      dpi: validDpi,
      use_direct_cm360: game.is_direct_cm360,
    });
  });

  el.inputSensNum.addEventListener('input', () => {
    const val = parseFloat(el.inputSensNum.value);
    if (Number.isFinite(val)) {
      const min = parseFloat(el.inputSensSlider.min);
      const max = parseFloat(el.inputSensSlider.max);
      el.inputSensSlider.value = String(Math.min(max, Math.max(min, val)));
      updateSliderTrackFill();
    }
    postIpcCoalesced('profile:draft', emitDraftUpdate, 45);
  });
  el.inputSensNum.addEventListener('change', flushCoalescedIpc);

  if (el.inputDpi) {
    el.inputDpi.addEventListener('input', () => {
      postIpcCoalesced('profile:draft', emitDraftUpdate, 45);
    });
    el.inputDpi.addEventListener('change', flushCoalescedIpc);
  }

  el.inputSensSlider.addEventListener('input', () => {
    if (!draftLocal) return;
    const val = parseFloat(el.inputSensSlider.value);
    if (Number.isFinite(val)) {
      const isDirect = draftLocal.use_direct_cm360 || draftLocal.game_id === 'GenericCm360';
      if (isDirect) {
        el.inputSensNum.value = formatCleanFloat(val, 2);
      } else if (draftLocal.game_id === 'MinecraftJava') {
        el.inputSensNum.value = String(Math.round(val));
      } else {
        el.inputSensNum.value = formatCleanFloat(val, 3);
      }
      updateSliderTrackFill();
      postIpcCoalesced('profile:draft', emitDraftUpdate, 33);
    }
  });
  el.inputSensSlider.addEventListener('change', flushCoalescedIpc);

  el.btnApplyActive.addEventListener('click', () => {
    if (!draftLocal) return;
    postIpc({
      type: 'apply_profile',
      ...readProfileFieldsForSubmit(),
    });
    profileNameDirty = false;
  });

  // Built-in Rust Sensitivity Converter event bindings (zero JS calculation logic)
  function sendConverterUpdate(preserveSrcSens, overrideSrc, overrideDst) {
    if (!state || !state.converter) return;
    const srcGame = overrideSrc || (el.convSrcGame && el.convSrcGame.value) || state.converter.src_game;
    const dstGame = overrideDst || (el.convDstGame && el.convDstGame.value) || state.converter.dst_game;
    const rawSens = el.convSrcSens ? parseFloat(el.convSrcSens.value) : NaN;
    const srcDpi = el.convSrcDpi ? parseInt(el.convSrcDpi.value, 10) : state.converter.src_dpi;
    const dstDpi = el.convDstDpi ? parseInt(el.convDstDpi.value, 10) : state.converter.dst_dpi;
    postIpc({
      type: 'update_converter',
      src_game: srcGame,
      dst_game: dstGame,
      src_sens: preserveSrcSens && Number.isFinite(rawSens) && rawSens > 0 ? rawSens : null,
      src_dpi: Number.isFinite(srcDpi) && srcDpi > 0 ? srcDpi : 800,
      dst_dpi: Number.isFinite(dstDpi) && dstDpi > 0 ? dstDpi : 800,
    });
  }

  if (el.tabProfilesEditor) {
    el.tabProfilesEditor.addEventListener('click', () => {
      pendingLoadoutTab = null;
      switchLoadoutTab('sensitivity');
      postIpc({ type: 'set_profiles_tab', converter: false });
    });
  }
  if (el.tabLoadoutCrosshair) {
    el.tabLoadoutCrosshair.addEventListener('click', () => {
      pendingLoadoutTab = null;
      switchLoadoutTab('crosshair');
    });
  }
  if (el.tabLoadoutArena) {
    el.tabLoadoutArena.addEventListener('click', () => {
      pendingLoadoutTab = null;
      switchLoadoutTab('arena');
    });
  }
  if (el.tabProfilesConverter) {
    el.tabProfilesConverter.addEventListener('click', () => {
      pendingLoadoutTab = null;
      switchLoadoutTab('converter');
      postIpc({ type: 'set_profiles_tab', converter: true });
    });
  }

  function bindParityFixList(listEl) {
    if (!listEl) return;
    listEl.addEventListener('click', (e) => {
      const fixBtn = e.target && e.target.closest ? e.target.closest('.parity-fix-btn') : null;
      if (fixBtn && fixBtn.dataset.fixKey) {
        postIpc({ type: 'fix_parity_issue', key: fixBtn.dataset.fixKey });
        return;
      }
      const ignBtn = e.target && e.target.closest ? e.target.closest('.parity-ignore-btn') : null;
      if (ignBtn && ignBtn.dataset.ignoreKey) {
        postIpc({ type: 'dismiss_parity_issue', key: ignBtn.dataset.ignoreKey });
      }
    });
  }
  bindParityFixList(el.profilesParityList);
  bindParityFixList(el.perfParityList);
  if (el.btnProfilesParityFixAll) {
    el.btnProfilesParityFixAll.addEventListener('click', () => postIpc({ type: 'fix_parity_issue', key: 'all' }));
  }
  if (el.btnPerfParityFixAll) {
    el.btnPerfParityFixAll.addEventListener('click', () => postIpc({ type: 'fix_parity_issue', key: 'all' }));
  }
  if (el.btnProfilesParityIgnoreAll) {
    el.btnProfilesParityIgnoreAll.addEventListener('click', () => postIpc({ type: 'dismiss_parity_issue', key: 'all' }));
  }
  if (el.btnPerfParityIgnoreAll) {
    el.btnPerfParityIgnoreAll.addEventListener('click', () => postIpc({ type: 'dismiss_parity_issue', key: 'all' }));
  }
  if (el.btnProfilesParityReset) {
    el.btnProfilesParityReset.addEventListener('click', () => postIpc({ type: 'dismiss_parity_issue', key: 'reset' }));
  }
  if (el.btnPerfParityReset) {
    el.btnPerfParityReset.addEventListener('click', () => postIpc({ type: 'dismiss_parity_issue', key: 'reset' }));
  }
  if (el.btnConvSwap) {
    el.btnConvSwap.addEventListener('click', () => postIpc({ type: 'swap_converter_games' }));
  }
  if (el.convSrcGame) {
    el.convSrcGame.addEventListener('change', () => sendConverterUpdate(false));
  }
  if (el.convDstGame) {
    el.convDstGame.addEventListener('change', () => sendConverterUpdate(true));
  }
  if (el.convSrcSens) {
    el.convSrcSens.addEventListener('input', () => {
      postIpcCoalesced('conv:update', () => sendConverterUpdate(true), 33);
    });
    el.convSrcSens.addEventListener('change', flushCoalescedIpc);
  }
  if (el.convSrcDpi) {
    el.convSrcDpi.addEventListener('input', () => {
      if (el.convDstDpi && state && state.converter && state.converter.dst_dpi === state.converter.src_dpi) {
        el.convDstDpi.value = el.convSrcDpi.value;
      }
      postIpcCoalesced('conv:update', () => sendConverterUpdate(true), 33);
    });
    el.convSrcDpi.addEventListener('change', flushCoalescedIpc);
  }
  if (el.convDstDpi) {
    el.convDstDpi.addEventListener('input', () => {
      postIpcCoalesced('conv:update', () => sendConverterUpdate(true), 33);
    });
    el.convDstDpi.addEventListener('change', flushCoalescedIpc);
  }
  document.querySelectorAll('.conv-pair-btn').forEach((btn) => {
    btn.addEventListener('click', () => {
      sendConverterUpdate(false, btn.getAttribute('data-src'), btn.getAttribute('data-dst'));
    });
  });
  if (el.convMatrixGrid) {
    el.convMatrixGrid.addEventListener('click', (e) => {
      const btn = e.target && e.target.closest ? e.target.closest('.conv-matrix-btn') : null;
      if (btn && btn.dataset.dstGame) {
        sendConverterUpdate(true, null, btn.dataset.dstGame);
      }
    });
  }
  if (el.btnConvCopy) {
    el.btnConvCopy.addEventListener('click', () => {
      if (!state || !state.converter) return;
      const val = state.converter.dst_is_cubic_pct
        ? state.converter.dst_sens.toFixed(1)
        : state.converter.dst_sens.toFixed(4);
      postIpc({ type: 'copy_to_clipboard', text: val });
    });
  }
  if (el.btnConvLoadDraft) {
    el.btnConvLoadDraft.addEventListener('click', () => postIpc({ type: 'apply_converter_profile', create_new: false }));
  }
  if (el.btnConvCreateProfile) {
    el.btnConvCreateProfile.addEventListener('click', () => postIpc({ type: 'apply_converter_profile', create_new: true }));
  }

  // Pause overlay & Results screen
  document.getElementById('btn-pause-resume').addEventListener('click', () => postIpc({ type: 'resume' }));
  document.getElementById('btn-pause-restart').addEventListener('click', () => postIpc({ type: 'restart_session' }));
  document.getElementById('btn-pause-setup').addEventListener('click', () => postIpc({ type: 'open_training_setup' }));
  document.getElementById('btn-pause-profiles').addEventListener('click', () => postIpc({ type: 'open_profiles' }));
  document.getElementById('btn-pause-settings').addEventListener('click', () => postIpc({ type: 'open_settings' }));
  document.getElementById('btn-pause-menu').addEventListener('click', () => postIpc({ type: 'back_to_menu' }));

  document.getElementById('btn-results-menu').addEventListener('click', () => postIpc({ type: 'back_to_menu' }));
  document.getElementById('btn-results-history').addEventListener('click', () => postIpc({ type: 'open_history' }));
  document.getElementById('btn-results-setup').addEventListener('click', () => postIpc({ type: 'open_training_setup' }));
  document.getElementById('btn-results-retry').addEventListener('click', () => postIpc({ type: 'retry_session' }));

  // History screen
  function emitHistoryFilters() {
    postIpc({
      type: 'set_history_filters',
      mode: el.histFilterMode.value || null,
      profile_id: el.histFilterProfile.value || null,
    });
  }
  el.histFilterMode.addEventListener('change', emitHistoryFilters);
  el.histFilterProfile.addEventListener('change', emitHistoryFilters);

  // Profile & Crosshair JSON Import / Export modal
  document.getElementById('btn-profile-import').addEventListener('click', () => openProfileIoModal('import', null, 'profile'));
  document.getElementById('btn-profile-export').addEventListener('click', () => {
    const targetId = (state && state.selected_id) || (state && state.active_id);
    if (targetId) postIpc({ type: 'export_profile_json', id: targetId });
  });
  document.getElementById('btn-profile-io-close').addEventListener('click', () => {
    el.profileIoModal.classList.add('hidden');
  });
  el.profileIoModal.addEventListener('click', (e) => {
    if (e.target === el.profileIoModal) el.profileIoModal.classList.add('hidden');
  });
  el.btnProfileIoBrowse.addEventListener('click', () => el.inputProfileFile.click());
  el.inputProfileFile.addEventListener('change', () => {
    const file = el.inputProfileFile.files && el.inputProfileFile.files[0];
    if (!file) return;
    const reader = new FileReader();
    reader.onload = () => {
      el.profileIoTextarea.value = String(reader.result || '');
      el.profileIoFeedback.textContent = `Loaded ${file.name}. Click IMPORT to continue.`;
      el.profileIoFeedback.classList.remove('is-error');
    };
    reader.readAsText(file);
    el.inputProfileFile.value = '';
  });
  el.btnProfileIoCopy.addEventListener('click', () => {
    const fullText = el.profileIoTextarea.value;
    el.profileIoTextarea.focus();
    el.profileIoTextarea.setSelectionRange(0, fullText.length);
    try {
      document.execCommand('copy');
    } catch (_) {}
    postIpc({ type: 'copy_to_clipboard', text: fullText });
    el.profileIoFeedback.textContent = 'Copied to clipboard.';
    el.profileIoFeedback.classList.remove('is-error');
  });
  el.btnProfileIoSubmit.addEventListener('click', () => {
    if (ioModalMode !== 'import') return;
    const raw = el.profileIoTextarea.value.trim();
    if (!raw) {
      el.profileIoFeedback.textContent = 'Paste exported text or choose a saved file first.';
      el.profileIoFeedback.classList.add('is-error');
      return;
    }
    if (ioEntityKind === 'crosshair') {
      xhairNameDirty = false;
    } else if (ioEntityKind === 'routine') {
      routineDirty = false;
      syncRoutineDirtyUi();
    } else {
      profileNameDirty = false;
    }
    const importCmd = ioEntityKind === 'crosshair'
      ? 'import_crosshair_profile_json'
      : ioEntityKind === 'routine'
        ? 'import_routine_json'
        : 'import_profile_json';
    postIpc({
      type: importCmd,
      json: raw,
    });
    el.profileIoModal.classList.add('hidden');
  });

  // Crosshair Profile CRUD listeners
  el.inputXhairName.addEventListener('input', () => {
    xhairNameDirty = true;
  });
  el.inputXhairName.addEventListener('keydown', (e) => {
    if (e.key === 'Enter' && state && state.settings) {
      e.preventDefault();
      xhairNameDirty = false;
      postIpc({
        type: 'rename_crosshair_profile',
        id: state.settings.crosshair_active_id,
        name: el.inputXhairName.value,
      });
    }
  });
  el.selectXhairProfile.addEventListener('change', () => {
    xhairNameDirty = false;
    postIpc({ type: 'select_crosshair_profile', id: el.selectXhairProfile.value });
  });
  document.getElementById('btn-xhair-rename').addEventListener('click', () => {
    if (!state || !state.settings) return;
    xhairNameDirty = false;
    postIpc({
      type: 'rename_crosshair_profile',
      id: state.settings.crosshair_active_id,
      name: el.inputXhairName.value,
    });
  });
  document.getElementById('btn-xhair-new').addEventListener('click', () => {
    xhairNameDirty = false;
    postIpc({ type: 'create_crosshair_profile' });
  });
  document.getElementById('btn-xhair-copy').addEventListener('click', () => {
    if (state && state.settings) {
      xhairNameDirty = false;
      postIpc({ type: 'duplicate_crosshair_profile', id: state.settings.crosshair_active_id });
    }
  });
  el.btnXhairDelete.addEventListener('click', () => {
    if (state && state.settings) {
      xhairNameDirty = false;
      postIpc({ type: 'delete_crosshair_profile', id: state.settings.crosshair_active_id });
    }
  });
  document.getElementById('btn-xhair-import').addEventListener('click', () => openProfileIoModal('import', null, 'crosshair'));
  document.getElementById('btn-xhair-export').addEventListener('click', () => {
    if (state && state.settings) {
      postIpc({ type: 'export_crosshair_profile_json', id: state.settings.crosshair_active_id });
    }
  });

  // Settings screen
  function bindBoolSwitch(btn, field) {
    if (!btn) return;
    btn.addEventListener('click', () => {
      if (!state || !state.settings) return;
      const nextVal = !state.settings[field];
      setSwitchState(btn, nextVal);
      playUiSfx(nextVal ? 'toggle_on' : 'toggle_off');
      applyOptimisticSettings({ [field]: nextVal });
    });
  }

  document.getElementById('btn-settings-reset').addEventListener('click', () => {
    xhairNameDirty = false;
    postIpc({ type: 'reset_settings_defaults' });
  });
  document.querySelectorAll('.settings-tab-btn').forEach((btn) => {
    btn.addEventListener('click', () => switchSettingsTab(btn.getAttribute('data-stab')));
  });
  const btnHudJumpLoadout = document.getElementById('btn-hud-jump-loadout');
  if (btnHudJumpLoadout) {
    btnHudJumpLoadout.addEventListener('click', () => {
      pendingLoadoutTab = 'crosshair';
      postIpc({ type: 'open_profiles' });
    });
  }
  const btnHudJumpTraining = document.getElementById('btn-hud-jump-training');
  if (btnHudJumpTraining) {
    btnHudJumpTraining.addEventListener('click', () => postIpc({ type: 'open_training_setup' }));
  }

  el.setResolution.addEventListener('change', () => {
    const parts = el.setResolution.value.split('x').map((n) => parseInt(n, 10));
    if (parts.length === 2 && Number.isFinite(parts[0]) && Number.isFinite(parts[1])) {
      applyOptimisticSettings({ resolution_width: parts[0], resolution_height: parts[1] }, 'graphics');
    }
  });
  el.setFpsCap.addEventListener('change', () =>
    applyOptimisticSettings({ fps_cap: el.setFpsCap.value }, 'graphics'),
  );
  bindBoolSwitch(el.swFullscreen, 'fullscreen');
  bindBoolSwitch(el.swVsync, 'vsync');
  if (el.setUiScale) {
    el.setUiScale.addEventListener('change', () => {
      const scale = parseInt(el.setUiScale.value, 10);
      if (Number.isFinite(scale)) applyOptimisticSettings({ ui_scale_percent: scale }, 'graphics');
    });
  }
  document.querySelectorAll('.fps-mode-btn').forEach((btn) => {
    btn.addEventListener('click', () =>
      applyOptimisticSettings({ fps_display: btn.getAttribute('data-mode') }, 'graphics'),
    );
  });
  bindBoolSwitch(el.chipFpsMinMax, 'fps_show_min_max_avg');
  bindBoolSwitch(el.chipFpsFrameMs, 'fps_show_frame_ms');
  bindBoolSwitch(el.chipFpsInputMs, 'fps_show_input_ms');
  bindBoolSwitch(el.chipFpsCpu, 'fps_show_cpu');
  bindBoolSwitch(el.chipFpsRam, 'fps_show_ram');
  bindBoolSwitch(el.chipFpsGpu, 'fps_show_gpu');

  // Performance tab controls, 5 calibration presets, tooltips & restart action
  if (el.btnPerfRestart) {
    el.btnPerfRestart.addEventListener('click', () => {
      flushCoalescedIpc();
      postIpc({ type: 'restart_app' });
    });
  }
  el.btnPerfPresetPotato.addEventListener('click', () => applyOptimisticSettings({
    perf_background_fps_cap: true,
    perf_webview_low_memory: false,
    perf_process_telemetry: false,
    perf_msaa: 'off',
    perf_target_mesh_quality: 'low',
    perf_lighting_quality: 'very_low',
    perf_render_scale_percent: 75,
  }, 'performance'));
  el.btnPerfPresetLow.addEventListener('click', () => applyOptimisticSettings({
    perf_background_fps_cap: true,
    perf_webview_low_memory: false,
    perf_process_telemetry: false,
    perf_msaa: 'off',
    perf_target_mesh_quality: 'low',
    perf_lighting_quality: 'low',
    perf_render_scale_percent: 85,
  }, 'performance'));
  el.btnPerfPresetMedium.addEventListener('click', () => applyOptimisticSettings({
    perf_background_fps_cap: true,
    perf_webview_low_memory: false,
    perf_process_telemetry: true,
    perf_msaa: '2x',
    perf_target_mesh_quality: 'medium',
    perf_lighting_quality: 'medium',
    perf_render_scale_percent: 100,
  }, 'performance'));
  el.btnPerfPresetHigh.addEventListener('click', () => applyOptimisticSettings({
    perf_background_fps_cap: true,
    perf_webview_low_memory: false,
    perf_process_telemetry: true,
    perf_msaa: '4x',
    perf_target_mesh_quality: 'high',
    perf_lighting_quality: 'medium',
    perf_render_scale_percent: 100,
  }, 'performance'));
  el.btnPerfPresetUltra.addEventListener('click', () => applyOptimisticSettings({
    perf_background_fps_cap: true,
    perf_webview_low_memory: false,
    perf_process_telemetry: true,
    perf_msaa: '8x',
    perf_target_mesh_quality: 'high',
    perf_lighting_quality: 'high',
    perf_render_scale_percent: 100,
  }, 'performance'));
  bindBoolSwitch(el.swPerfBgCap, 'perf_background_fps_cap');
  bindBoolSwitch(el.swPerfWebviewLow, 'perf_webview_low_memory');
  bindBoolSwitch(el.swPerfTelemetry, 'perf_process_telemetry');
  if (el.setPerfGpu) {
    el.setPerfGpu.addEventListener('change', () =>
      applyOptimisticSettings({ perf_gpu_preference: el.setPerfGpu.value }, 'performance'),
    );
  }
  bindBoolSwitch(el.swPerfMt, 'perf_multithreading');
  el.setPerfThreads.addEventListener('change', () => {
    const val = parseInt(el.setPerfThreads.value, 10);
    if (Number.isFinite(val)) {
      applyOptimisticSettings({ perf_worker_threads: Math.max(0, val) }, 'performance');
    }
  });
  uiNodes.perfMsaaBtns.forEach((btn) => {
    btn.addEventListener('click', () =>
      applyOptimisticSettings({ perf_msaa: btn.getAttribute('data-msaa') }, 'performance'),
    );
  });
  uiNodes.perfMeshBtns.forEach((btn) => {
    btn.addEventListener('click', () =>
      applyOptimisticSettings({ perf_target_mesh_quality: btn.getAttribute('data-qual') }, 'performance'),
    );
  });
  uiNodes.perfLightingBtns.forEach((btn) => {
    btn.addEventListener('click', () =>
      applyOptimisticSettings({ perf_lighting_quality: btn.getAttribute('data-light') }, 'performance'),
    );
  });
  uiNodes.perfScaleBtns.forEach((btn) => {
    btn.addEventListener('click', () => {
      const scale = parseInt(btn.getAttribute('data-scale'), 10);
      if (Number.isFinite(scale)) {
        applyOptimisticSettings({ perf_render_scale_percent: scale }, 'performance');
      }
    });
  });
  uiNodes.perfLatencyBtns.forEach((btn) => {
    btn.addEventListener('click', () => {
      const lat = parseInt(btn.getAttribute('data-lat'), 10);
      if (Number.isFinite(lat)) {
        applyOptimisticSettings({ perf_max_frame_latency: lat }, 'performance');
      }
    });
  });

  document.addEventListener('mouseover', (e) => {
    const btn = e.target && e.target.closest ? e.target.closest('.info-tip-btn') : null;
    if (btn) showPerfTooltip(btn);
  });
  document.addEventListener('mouseout', (e) => {
    const btn = e.target && e.target.closest ? e.target.closest('.info-tip-btn') : null;
    if (btn && activePerfTipBtn === btn) hidePerfTooltip();
  });
  document.addEventListener('focusin', (e) => {
    const btn = e.target && e.target.closest ? e.target.closest('.info-tip-btn') : null;
    if (btn) showPerfTooltip(btn);
  });
  document.addEventListener('focusout', (e) => {
    const btn = e.target && e.target.closest ? e.target.closest('.info-tip-btn') : null;
    if (btn && activePerfTipBtn === btn) hidePerfTooltip();
  });
  const settingsScroll = document.querySelector('#screen-settings .settings-scroll');
  if (settingsScroll) settingsScroll.addEventListener('scroll', hidePerfTooltip);

  bindBoolSwitch(el.swAudioMuted, 'audio_muted');
  bindBoolSwitch(el.swSpawnCue, 'audio_play_spawn_cue');
  bindBoolSwitch(el.swAudioUiSfx, 'audio_play_ui_sfx');
  [
    [el.setAudioMaster, el.valAudioMaster, 'audio_master'],
    [el.setAudioHit, el.valAudioHit, 'audio_hit'],
    [el.setAudioMiss, el.valAudioMiss, 'audio_miss'],
    [el.setAudioSpawn, el.valAudioSpawn, 'audio_spawn'],
    [el.setAudioUiSfx, el.valAudioUiSfx, 'audio_ui_sfx'],
  ].forEach(([slider, label, field]) => {
    if (!slider || !label) return;
    slider.addEventListener('input', () => {
      const pct = parseInt(slider.value, 10) || 0;
      label.textContent = `${pct}%`;
      setRangeFill(slider);
      postIpcCoalesced('settings:' + field, () => updateSettings({ [field]: pct / 100 }), 33);
    });
    slider.addEventListener('change', () => {
      flushCoalescedIpc();
      if (field === 'audio_ui_sfx') playUiSfx('click');
    });
  });

  bindBoolSwitch(el.swCleanMode, 'hud_clean_mode');
  bindBoolSwitch(el.swSessionPill, 'hud_show_session_pill');
  bindBoolSwitch(el.swXhairVisible, 'hud_visible');
  bindBoolSwitch(el.swGateLmb, 'session_require_lmb_start');
  bindBoolSwitch(el.swResumeCountdown, 'session_countdown_on_resume');
  bindBoolSwitch(el.swVmVisible, 'viewmodel_visible');
  el.btnVmRight.addEventListener('click', () =>
    applyOptimisticSettings({ viewmodel_left_handed: false }, 'hud'),
  );
  el.btnVmLeft.addEventListener('click', () =>
    applyOptimisticSettings({ viewmodel_left_handed: true }, 'hud'),
  );

  const applyOptimisticArenaSetting = (patch) => {
    if (state && state.settings) {
      Object.assign(state.settings, patch);
      if (
        patch.arena_sky
        && patch.arena_sky !== 'solid_theme'
        && state.settings.arena_enclosure === 'enclosed'
        && !patch.arena_enclosure
      ) {
        state.settings.arena_enclosure = 'open_curb';
      }
      renderArenaControls(state.settings);
    }
    updateSettings(patch);
  };

  [
    [el.setArenaTheme, 'arena_theme'],
    [el.setArenaPattern, 'arena_pattern'],
    [el.setArenaSky, 'arena_sky'],
  ].forEach(([node, key]) => {
    if (node) {
      node.addEventListener('change', () => applyOptimisticArenaSetting({ [key]: node.value }));
    }
  });
  uiNodes.arenaEncBtns.forEach((btn) => {
    btn.addEventListener('click', () =>
      applyOptimisticArenaSetting({ arena_enclosure: btn.getAttribute('data-enc') }),
    );
  });
  uiNodes.targetThemeBtns.forEach((btn) => {
    btn.addEventListener('click', () =>
      applyOptimisticArenaSetting({ arena_target_color: btn.getAttribute('data-target-color') }),
    );
  });

  bindBoolSwitch(el.swXhairDot, 'crosshair_show_center_dot');
  bindBoolSwitch(el.swXhairOutline, 'crosshair_outline_enabled');

  document.querySelectorAll('.swatch-btn').forEach((btn) => {
    btn.addEventListener('click', () =>
      applyOptimisticSettings({ crosshair_color: btn.getAttribute('data-color') }),
    );
  });
  el.setXhairColor.addEventListener('input', () => {
    const hex = el.setXhairColor.value.toUpperCase();
    el.valXhairHex.textContent = hex;
    if (state && state.settings) {
      state.settings.crosshair_color = hex;
      renderCrosshairPreview(state.settings);
    }
    postIpcCoalesced('settings:crosshair_color', () => updateSettings({ crosshair_color: hex }), 33);
  });
  el.setXhairColor.addEventListener('change', flushCoalescedIpc);
  [
    [el.setXhairLen, el.valXhairLen, 'crosshair_length_px', ' px', 1],
    [el.setXhairThick, el.valXhairThick, 'crosshair_thickness_px', ' px', 1],
    [el.setXhairGap, el.valXhairGap, 'crosshair_gap_px', ' px', 1],
    [el.setXhairDotSize, el.valXhairDotSize, 'crosshair_dot_size_px', ' px', 1],
    [el.setXhairOutThick, el.valXhairOutThick, 'crosshair_outline_thickness_px', ' px', 1],
    [el.setXhairOpacity, el.valXhairOpacity, 'crosshair_opacity', '%', 0.01],
  ].forEach(([slider, label, field, unit, scale]) => {
    slider.addEventListener('input', () => {
      const v = parseFloat(slider.value) || 0;
      label.textContent = `${v}${unit}`;
      setRangeFill(slider);
      const scaled = v * scale;
      if (state && state.settings) {
        state.settings[field] = scaled;
        renderCrosshairPreview(state.settings);
      }
      postIpcCoalesced('settings:' + field, () => updateSettings({ [field]: scaled }), 33);
    });
    slider.addEventListener('change', flushCoalescedIpc);
  });

  // Global keyboard shortcuts inside WebView (Esc, F3, F11, Alt+Enter only)
  window.addEventListener('keydown', (e) => {
    const activeTag = document.activeElement ? document.activeElement.tagName : '';
    const editingField = activeTag === 'INPUT' || activeTag === 'SELECT' || activeTag === 'TEXTAREA';

    if (e.key === 'Escape') {
      if (editingField && document.activeElement) {
        e.preventDefault();
        document.activeElement.blur();
        return;
      }
      if (!el.profileIoModal.classList.contains('hidden')) {
        e.preventDefault();
        el.profileIoModal.classList.add('hidden');
        return;
      }
      if (state && state.screen === 'paused') {
        e.preventDefault();
        postIpc({ type: 'resume' });
      } else if (
        state
        && ['profiles', 'training_setup', 'history', 'settings', 'results'].includes(state.screen)
      ) {
        e.preventDefault();
        postIpc({ type: 'back_from_screen' });
      }
    } else if (e.key === 'F3') {
      e.preventDefault();
      postIpc({ type: 'cycle_fps_mode' });
    } else if (e.key === 'F11' || (e.altKey && e.key === 'Enter')) {
      e.preventDefault();
      postIpc({ type: 'toggle_fullscreen' });
    }
  });

  window.addEventListener('contextmenu', (e) => e.preventDefault());

  function reportWebviewFocus() {
    postIpc({ type: 'webview_focus', focused: !document.hidden && document.hasFocus() });
  }
  window.addEventListener('focus', () => postIpc({ type: 'webview_focus', focused: true }));
  window.addEventListener('blur', () => postIpc({ type: 'webview_focus', focused: false }));
  document.addEventListener('visibilitychange', reportWebviewFocus);

  // Global Option-A procedural UI SFX (clicks & selects only — never hover)
  const UI_SFX_SKIP_IDS = new Set([
    'btn-enter-arena',
    'nav-quick-start',
    'btn-setup-start',
    'btn-routine-start',
    'btn-main-quick-routine',
    'btn-profiles-arena-cta',
    'btn-pause-resume',
    'btn-pause-restart',
    'btn-results-retry',
    'btn-apply-active',
    'btn-import-valorant-cfg',
    'btn-setup-bot-head',
    'btn-profiles-parity-fixall',
    'btn-perf-parity-fixall',
    'btn-main-parity-ignore',
    'btn-profiles-parity-ignoreall',
    'btn-profiles-parity-reset',
    'btn-perf-parity-ignoreall',
    'btn-perf-parity-reset',
    'btn-perf-restart',
    'nav-quit',
    'home-nav-quit',
  ]);
  document.addEventListener('click', (e) => {
    const target = e.target && e.target.closest
      ? e.target.closest('button, .mode-card, .profile-item, [role="option"]')
      : null;
    if (!target || target.disabled) return;
    if (UI_SFX_SKIP_IDS.has(target.id)) return;
    if (
      target.classList.contains('toggle-switch')
      || target.classList.contains('parity-fix-btn')
      || target.classList.contains('parity-ignore-btn')
      || target.hasAttribute('data-custom-sfx')
    ) return;
    playUiSfx('click');
  });
  document.addEventListener('change', (e) => {
    const target = e.target;
    if (target && target.tagName === 'SELECT') {
      playUiSfx('click');
    }
  });

  // Signal Rust that DOM and window.__aimritualsUpdate are ready
  postIpc({ type: 'ready' });
  reportWebviewFocus();
})();
