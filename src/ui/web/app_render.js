  function formatPresetSlug(slug) {
    if (!slug) return '';
    return String(slug)
      .split('_')
      .filter(Boolean)
      .map((w) => w.charAt(0).toUpperCase() + w.slice(1))
      .join(' ');
  }

  function renderGlobalTopNav(s) {
    const a = s.active_profile;
    if (el.pillName && a) el.pillName.textContent = a.name;
    if (el.pillSens && a) el.pillSens.textContent = formatSensSummary(a);
    if (el.mainCreatorName && s.settings && s.settings.creator_credit) {
      el.mainCreatorName.textContent = s.settings.creator_credit;
    }

    const fromPause = Boolean(s.opened_from_pause);
    if (el.btnTopReturnPause) {
      el.btnTopReturnPause.classList.toggle('hidden', !fromPause);
    }
    if (Array.isArray(uiNodes.globalNavTabs)) {
      for (const btn of uiNodes.globalNavTabs) {
        const navScreen = btn.getAttribute('data-nav');
        btn.classList.toggle('is-active', navScreen === s.screen);
        btn.disabled = fromPause && navScreen !== s.screen;
      }
    }
  }

  function renderMainMenu(s) {
    const a = s.active_profile;
    const ts = s.training_setup;
    if (el.homeCreatorName && s.settings && s.settings.creator_credit) {
      el.homeCreatorName.textContent = s.settings.creator_credit;
    }
    if (el.homePillName && a) el.homePillName.textContent = a.name;
    if (el.homePillSens && a) el.homePillSens.textContent = formatSensSummary(a);

    el.heroModeValue.textContent = `${ts.mode_name} \u2022 ${ts.difficulty_label} (${Math.round(ts.duration_secs)}s)`;
    el.heroMeta.textContent = `${a.name} \u2022 ${formatSensSummary(a)}`;
    if (el.mainCrashBanner && el.mainCrashText) {
      if (s.crash_notice) {
        el.mainCrashText.textContent = s.crash_notice;
        el.mainCrashBanner.classList.remove('hidden');
      } else {
        el.mainCrashText.textContent = '';
        el.mainCrashBanner.classList.add('hidden');
      }
    }

    if (el.homeParityRow && el.btnMainParityJump && el.mainParityText && s.parity_check) {
      const issues = Array.isArray(s.parity_check.issues) ? s.parity_check.issues : [];
      const showWarn = !s.parity_check.optimal && issues.length > 0;
      el.homeParityRow.classList.toggle('hidden', !showWarn);
      if (showWarn) {
        el.btnMainParityJump.classList.add('is-warn');
        el.btnMainParityJump.classList.remove('is-ok');
        const n = issues.length;
        el.mainParityText.textContent = `${n} setup warning${n === 1 ? '' : 's'} — click to review & fix`;
      }
    }
  }

  function renderPause(s) {
    const a = s.active_profile;
    const sess = s.session;
    const acc = Number(sess.accuracy_pct || 0).toFixed(1);
    if (sess.mode === 'Tracking') {
      el.pauseProgress.textContent = `${formatClock(sess.remaining_secs)} remaining \u2022 ${acc}% On Target \u2022 ${sess.score} pts`;
    } else if (sess.mode === 'HpTracking') {
      el.pauseProgress.textContent = `${formatClock(sess.remaining_secs)} remaining \u2022 ${sess.hits} Kills \u2022 ${acc}% On Target`;
    } else {
      el.pauseProgress.textContent = `${formatClock(sess.remaining_secs)} remaining \u2022 ${sess.hits} Hits \u2022 ${acc}% Acc`;
    }
    el.pauseTelemetry.textContent = `${a.name} \u2022 ${formatSensSummary(a)}`;
    if (el.pauseRoutineBanner) {
      if (s.routine_active_banner) {
        el.pauseRoutineBanner.textContent = s.routine_active_banner;
        el.pauseRoutineBanner.classList.remove('hidden');
      } else {
        el.pauseRoutineBanner.textContent = '';
        el.pauseRoutineBanner.classList.add('hidden');
      }
    }
  }

  function modeIconSvg(modeId) {
    switch (modeId) {
      case 'Gridshot':
        return '<rect x="4" y="4" width="6" height="6" rx="1"/><rect x="14" y="4" width="6" height="6" rx="1"/><rect x="4" y="14" width="6" height="6" rx="1"/><rect x="14" y="14" width="6" height="6" rx="1"/>';
      case 'Flick':
        return '<polygon points="13 2 3 14 12 14 11 22 21 10 12 10 13 2"/>';
      case 'Tracking':
        return '<path d="M3 16c4-8 6 8 10 0s4-8 8-2"/>';
      case 'HpTracking':
        return '<rect x="3" y="4" width="18" height="4" rx="1.5"/><circle cx="12" cy="15" r="5"/>';
      case 'TargetSwitching':
        return '<circle cx="6" cy="18" r="2.8"/><circle cx="18" cy="6" r="2.8"/><circle cx="18" cy="18" r="2.8"/><line x1="8.2" y1="16" x2="15.8" y2="8.2"/><line x1="9" y1="18" x2="15" y2="18"/>';
      case 'Strafeshot':
        return '<path d="M4 12h16M7 9l-3 3 3 3M17 9l3 3-3 3"/>';
      case 'Spidershot':
        return '<circle cx="12" cy="12" r="2.5"/><path d="M12 3v4M12 17v4M3 12h4M17 12h4M5.6 5.6l2.8 2.8M15.6 15.6l2.8 2.8M18.4 5.6l-2.8 2.8M8.4 15.6l-2.8 2.8"/>';
      case 'Microshot':
        return '<circle cx="10" cy="10" r="2"/><circle cx="15" cy="11" r="1.5"/><circle cx="12" cy="15" r="1.8"/><circle cx="12" cy="12" r="8"/>';
      case 'ReflexShot':
        return '<circle cx="12" cy="13" r="7"/><path d="M12 9v4l2.5 2M9 3h6"/>';
      case 'RandomChaos':
        return '<polygon points="12 2 15 8.5 22 9.5 17 14.5 18.2 21.5 12 18 5.8 21.5 7 14.5 2 9.5 9 8.5"/>';
      default:
        return '<circle cx="12" cy="12" r="9"/><circle cx="12" cy="12" r="3"/>';
    }
  }

  function ensureModeCards(modes) {
    if (!Array.isArray(modes) || modes.length === 0 || el.modesGrid.children.length === modes.length) return;
    const frag = document.createDocumentFragment();
    for (const m of modes) {
      const btn = document.createElement('button');
      btn.type = 'button';
      btn.className = 'mode-card';
      btn.setAttribute('data-mode', m.id);
      btn.setAttribute('aria-pressed', 'false');
      const head = document.createElement('div');
      head.className = 'mode-card-head';

      const iconBox = document.createElement('div');
      iconBox.className = 'mode-icon-box';
      const svgMarkup = `<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">${modeIconSvg(m.id)}</svg>`;
      const parsedIcon = new DOMParser().parseFromString(svgMarkup, 'image/svg+xml').documentElement;
      if (parsedIcon && parsedIcon.nodeName.toLowerCase() === 'svg') {
        iconBox.appendChild(document.importNode(parsedIcon, true));
      }

      const headRight = document.createElement('div');
      headRight.className = 'mode-head-right';
      const catTag = document.createElement('span');
      catTag.className = 'mode-cat-tag';
      catTag.textContent = m.category;
      const selPill = document.createElement('span');
      selPill.className = 'mode-selected-pill hidden';
      selPill.textContent = 'SELECTED';
      headRight.append(catTag, selPill);
      head.append(iconBox, headRight);

      const body = document.createElement('div');
      const titleEl = document.createElement('div');
      titleEl.className = 'mode-title';
      titleEl.textContent = m.display_name;
      const descEl = document.createElement('div');
      descEl.className = 'mode-desc';
      descEl.textContent = m.short_desc;
      body.append(titleEl, descEl);

      btn.append(head, body);
      frag.appendChild(btn);
    }
    el.modesGrid.replaceChildren(frag);
    uiNodes.modeCards = Array.from(el.modesGrid.querySelectorAll('.mode-card')).map((card) => ({
      card,
      mode: card.getAttribute('data-mode'),
      pill: card.querySelector('.mode-selected-pill'),
    }));
  }

  const ROUTINE_DIFFS = ['Easy', 'Medium', 'Hard', 'Custom'];
  const ROUTINE_DUR_CHIPS = [30, 45, 60, 90];
  const ROUTINE_COUNT_LIMITS = {
    StaticClicking: [1, 10, 'Targets'],
    Gridshot: [1, 6, 'Active Dots'],
    HpTracking: [1, 5, 'Targets'],
    Strafeshot: [1, 6, 'Targets'],
    TargetSwitching: [2, 8, 'Targets'],
    Microshot: [1, 3, 'Targets'],
    RandomChaos: [1, 10, 'Targets'],
  };

  function cloneRoutine(r) {
    return {
      id: r.id,
      name: String(r.name || 'Custom Routine'),
      description: String(r.description || ''),
      steps: Array.isArray(r.steps)
        ? r.steps.map((st) => ({
            mode: st.mode || 'StaticClicking',
            difficulty: st.difficulty || 'Medium',
            duration_secs: Number.isFinite(Number(st.duration_secs)) ? Number(st.duration_secs) : 45,
            target_size_scale: Number.isFinite(Number(st.target_size_scale)) ? Number(st.target_size_scale) : 1.0,
            valorant_bot_head_scale: Boolean(st.valorant_bot_head_scale),
            custom_params: st.custom_params ? { ...st.custom_params } : null,
          }))
        : [],
    };
  }

  function formatDurationLabel(totalSecs) {
    const rounded = Math.max(0, Math.round(totalSecs));
    if (rounded < 60) return `${rounded}s`;
    const mins = Math.floor(rounded / 60);
    const secs = rounded % 60;
    return secs === 0 ? `${mins}m` : `${mins}m ${secs}s`;
  }

  function syncRoutineDirtyUi() {
    if (el.routineDirtyPill) {
      el.routineDirtyPill.classList.toggle('hidden', !routineDirty);
    }
  }

  function markRoutineDirty() {
    routineDirty = true;
    syncRoutineDirtyUi();
  }

  function updateRoutineDurationSummary() {
    syncRoutineDirtyUi();
    if (!routineDraft) {
      el.routineTotalDur.textContent = '0s \u2022 0 STAGES';
      el.btnRoutineSave.disabled = true;
      el.btnRoutineStart.disabled = true;
      if (el.btnRoutineAddStep) el.btnRoutineAddStep.disabled = true;
      return;
    }
    const steps = routineDraft.steps || [];
    const totalSecs = steps.reduce((sum, st) => sum + (Number(st.duration_secs) || 0), 0);
    el.routineTotalDur.textContent = `${formatDurationLabel(totalSecs)} \u2022 ${steps.length} STAGE${steps.length === 1 ? '' : 'S'}`;
    el.btnRoutineSave.disabled = steps.length === 0;
    el.btnRoutineStart.disabled = steps.length === 0;
    if (el.btnRoutineAddStep) el.btnRoutineAddStep.disabled = steps.length >= 20;
  }

  function buildRoutineDraftPayload() {
    if (!routineDraft) return null;
    return {
      id: routineDraft.id,
      name: el.inputRoutineName.value.trim() || routineDraft.name || 'Custom Routine',
      description: el.inputRoutineDesc.value.trim(),
      steps: (routineDraft.steps || []).map((st) => ({
        mode: st.mode,
        difficulty: st.difficulty,
        duration_secs: Math.min(600, Math.max(5, Number(st.duration_secs) || 45)),
        target_size_scale: Math.min(1.5, Math.max(0.35, Number(st.target_size_scale) || 1.0)),
        valorant_bot_head_scale: Boolean(st.valorant_bot_head_scale),
        custom_params: st.custom_params || null,
      })),
    };
  }

  function getRoutineModePresetParams(modeList, modeId, difficulty) {
    const info = (modeList || []).find((m) => m.id === modeId) || (modeList || [])[0];
    if (info) {
      if (difficulty === 'Easy' && info.easy_params) return info.easy_params;
      if (difficulty === 'Hard' && info.hard_params) return info.hard_params;
      if (info.medium_params) return info.medium_params;
    }
    if (state && state.training_setup && state.training_setup.effective_params) {
      return state.training_setup.effective_params;
    }
    return {
      target_radius: 0.30,
      target_speed: 3.4,
      spawn_distance_min: 9.5,
      spawn_distance_max: 13.5,
      angular_range_deg: 28.0,
      min_angular_offset_deg: 9.0,
      target_count: 3,
      direction_change_interval: 1.0,
      tracking_pattern: 'SmoothRandom',
      grid_size: 4,
      grid_box_size: 3.6,
      hp_hold_to_fire: false,
      hp_regen_enabled: false,
      hp_ttk_secs: 0.9,
      target_lifetime_secs: 0.9,
      strafe_vertical_bob: 0.0,
    };
  }

  function ensureStepCustomParams(step, modeList) {
    if (!step.custom_params) {
      step.custom_params = { ...getRoutineModePresetParams(modeList, step.mode, step.difficulty) };
    }
    return step.custom_params;
  }

  function renderRoutineStepsEditor(tsOrModes) {
    if (!routineDraft) {
      el.routineStepsList.textContent = '';
      updateRoutineDurationSummary();
      return;
    }
    const tsObj = Array.isArray(tsOrModes)
      ? {
          modes: tsOrModes,
          patterns: (state && state.training_setup && state.training_setup.patterns) || [],
        }
      : (tsOrModes || (state && state.training_setup) || {});

    const modeList = Array.isArray(tsObj.modes) && tsObj.modes.length > 0
      ? tsObj.modes
      : [{ id: 'StaticClicking', display_name: 'Static Clicking' }];
    const patternList = Array.isArray(tsObj.patterns) && tsObj.patterns.length > 0
      ? tsObj.patterns
      : [
          { id: 'Linear', label: 'Linear' },
          { id: 'SineWave', label: 'Sine Wave' },
          { id: 'Circular', label: 'Circular' },
          { id: 'RandomDirection', label: 'Random Direction' },
          { id: 'SmoothRandom', label: 'Smooth Random' },
          { id: 'ReactiveStrafe', label: 'Reactive Strafe (AD-AD)' },
        ];

    const steps = routineDraft.steps || [];
    const frag = document.createDocumentFragment();

    steps.forEach((step, idx) => {
      const card = document.createElement('div');
      card.className = 'routine-step-card';

      const basePreset = getRoutineModePresetParams(modeList, step.mode, step.difficulty);
      const effectiveStepParams = step.custom_params
        ? { ...basePreset, ...step.custom_params }
        : basePreset;

      // Header row: STAGE #idx | Mode | Difficulty | Ops (Up, Down, Duplicate, Remove)
      const head = document.createElement('div');
      head.className = 'routine-step-head';

      const idxEl = document.createElement('span');
      idxEl.className = 'routine-step-idx';
      idxEl.textContent = `STAGE #${idx + 1}`;

      const modeSel = document.createElement('select');
      modeSel.title = 'Training drill mode';
      for (const m of modeList) {
        const opt = document.createElement('option');
        opt.value = m.id;
        opt.textContent = m.display_name;
        modeSel.appendChild(opt);
      }
      modeSel.value = step.mode;
      modeSel.addEventListener('change', () => {
        step.mode = modeSel.value;
        step.custom_params = null;
        markRoutineDirty();
        renderRoutineStepsEditor(tsObj);
      });

      const diffSel = document.createElement('select');
      diffSel.title = 'Difficulty preset';
      for (const d of ROUTINE_DIFFS) {
        const opt = document.createElement('option');
        opt.value = d;
        opt.textContent = d;
        diffSel.appendChild(opt);
      }
      diffSel.value = step.difficulty;
      diffSel.addEventListener('change', () => {
        const prevCustom = step.custom_params;
        step.difficulty = diffSel.value;
        if (step.difficulty === 'Custom' && !prevCustom) {
          step.custom_params = { ...getRoutineModePresetParams(modeList, step.mode, 'Medium') };
        }
        markRoutineDirty();
        renderRoutineStepsEditor(tsObj);
      });

      const ops = document.createElement('div');
      ops.className = 'routine-step-ops';

      const upBtn = document.createElement('button');
      upBtn.type = 'button';
      upBtn.className = 'routine-icon-btn';
      upBtn.title = 'Move stage up';
      upBtn.textContent = '\u2191';
      upBtn.disabled = idx === 0;
      upBtn.addEventListener('click', () => {
        if (idx === 0) return;
        const tmp = steps[idx - 1];
        steps[idx - 1] = steps[idx];
        steps[idx] = tmp;
        markRoutineDirty();
        renderRoutineStepsEditor(tsObj);
      });

      const dnBtn = document.createElement('button');
      dnBtn.type = 'button';
      dnBtn.className = 'routine-icon-btn';
      dnBtn.title = 'Move stage down';
      dnBtn.textContent = '\u2193';
      dnBtn.disabled = idx === steps.length - 1;
      dnBtn.addEventListener('click', () => {
        if (idx >= steps.length - 1) return;
        const tmp = steps[idx + 1];
        steps[idx + 1] = steps[idx];
        steps[idx] = tmp;
        markRoutineDirty();
        renderRoutineStepsEditor(tsObj);
      });

      const dupBtn = document.createElement('button');
      dupBtn.type = 'button';
      dupBtn.className = 'routine-icon-btn';
      dupBtn.title = 'Duplicate stage';
      dupBtn.textContent = '\u2750';
      dupBtn.disabled = steps.length >= 20;
      dupBtn.addEventListener('click', () => {
        if (steps.length >= 20) return;
        const copy = {
          mode: step.mode,
          difficulty: step.difficulty,
          duration_secs: Number(step.duration_secs) || 45,
          target_size_scale: Number(step.target_size_scale) || 1.0,
          valorant_bot_head_scale: Boolean(step.valorant_bot_head_scale),
          custom_params: step.custom_params ? { ...step.custom_params } : null,
        };
        steps.splice(idx + 1, 0, copy);
        markRoutineDirty();
        renderRoutineStepsEditor(tsObj);
      });

      const delBtn = document.createElement('button');
      delBtn.type = 'button';
      delBtn.className = 'routine-icon-btn is-del';
      delBtn.title = 'Remove stage';
      delBtn.textContent = '\u00D7';
      delBtn.disabled = steps.length <= 1;
      delBtn.addEventListener('click', () => {
        if (steps.length <= 1) return;
        steps.splice(idx, 1);
        markRoutineDirty();
        renderRoutineStepsEditor(tsObj);
      });

      ops.append(upBtn, dnBtn, dupBtn, delBtn);
      head.append(idxEl, modeSel, diffSel, ops);

      // Middle controls: Duration box + Target Size box
      const controls = document.createElement('div');
      controls.className = 'routine-step-controls';

      // Box 1: Duration
      const durBox = document.createElement('div');
      durBox.className = 'routine-ctrl-box';

      const durTop = document.createElement('div');
      durTop.className = 'routine-ctrl-top';
      const durLabel = document.createElement('span');
      durLabel.className = 'routine-ctrl-label';
      durLabel.textContent = 'DURATION (SEC)';
      const durVal = document.createElement('span');
      durVal.className = 'mono';
      durVal.style.cssText = 'font-size:11px;font-weight:700;color:var(--lavender);';
      durVal.textContent = formatDurationLabel(step.duration_secs);
      durTop.append(durLabel, durVal);

      const durRow = document.createElement('div');
      durRow.className = 'routine-ctrl-row';
      const durIn = document.createElement('input');
      durIn.type = 'number';
      durIn.min = '5';
      durIn.max = '600';
      durIn.step = '5';
      durIn.title = 'Stage duration in seconds (5–600s)';
      durIn.value = String(Math.round(Number(step.duration_secs) || 45));

      const durChips = ROUTINE_DUR_CHIPS.map((chipSec) => {
        const chip = document.createElement('button');
        chip.type = 'button';
        chip.className = 'routine-chip-btn' + (Math.round(Number(step.duration_secs) || 45) === chipSec ? ' is-active' : '');
        chip.textContent = `${chipSec}s`;
        chip.addEventListener('click', () => {
          step.duration_secs = chipSec;
          durIn.value = String(chipSec);
          durVal.textContent = formatDurationLabel(chipSec);
          durChips.forEach((c, ci) => c.classList.toggle('is-active', ROUTINE_DUR_CHIPS[ci] === chipSec));
          markRoutineDirty();
          updateRoutineDurationSummary();
        });
        return chip;
      });

      durIn.addEventListener('input', () => {
        const val = parseFloat(durIn.value);
        if (Number.isFinite(val)) {
          const clamped = Math.min(600, Math.max(5, val));
          step.duration_secs = clamped;
          durVal.textContent = formatDurationLabel(clamped);
          durChips.forEach((c, ci) => c.classList.toggle('is-active', Math.round(clamped) === ROUTINE_DUR_CHIPS[ci]));
          markRoutineDirty();
          updateRoutineDurationSummary();
        }
      });
      durIn.addEventListener('change', () => {
        const val = parseFloat(durIn.value);
        const clamped = Math.min(600, Math.max(5, Number.isFinite(val) ? val : 45));
        step.duration_secs = clamped;
        durIn.value = String(Math.round(clamped));
        durVal.textContent = formatDurationLabel(clamped);
        durChips.forEach((c, ci) => c.classList.toggle('is-active', Math.round(clamped) === ROUTINE_DUR_CHIPS[ci]));
        updateRoutineDurationSummary();
      });

      durRow.append(durIn, ...durChips);
      durBox.append(durTop, durRow);

      // Box 2: Target Size & Bot Head
      const sizeBox = document.createElement('div');
      sizeBox.className = 'routine-ctrl-box';

      const sizeTop = document.createElement('div');
      sizeTop.className = 'routine-ctrl-top';
      const sizeLabel = document.createElement('span');
      sizeLabel.className = 'routine-ctrl-label';
      sizeLabel.textContent = 'TARGET SIZE';
      const sizeVal = document.createElement('span');
      sizeVal.className = 'mono';
      sizeVal.style.cssText = 'font-size:11px;font-weight:700;color:var(--lavender);';

      const updateSizeReadout = () => {
        const sc = Math.min(1.5, Math.max(0.35, Number(step.target_size_scale) || 1.0));
        if (step.valorant_bot_head_scale) {
          sizeVal.textContent = 'BOT HEAD (0.105m)';
        } else {
          const baseRad = Number(effectiveStepParams.target_radius) || 0.30;
          const effRad = Math.min(1.15, Math.max(0.095, baseRad * sc));
          sizeVal.textContent = `${sc.toFixed(2)}x (${effRad.toFixed(2)}m)`;
        }
      };
      updateSizeReadout();
      sizeTop.append(sizeLabel, sizeVal);

      const sizeRow = document.createElement('div');
      sizeRow.className = 'routine-ctrl-row';
      const sizeSlider = document.createElement('input');
      sizeSlider.type = 'range';
      sizeSlider.className = 'violet-slider routine-size-slider';
      sizeSlider.min = '0.35';
      sizeSlider.max = '1.50';
      sizeSlider.step = '0.05';
      sizeSlider.value = Math.min(1.5, Math.max(0.35, Number(step.target_size_scale) || 1.0)).toFixed(2);
      setRangeFill(sizeSlider);

      const botHeadBtn = document.createElement('button');
      botHeadBtn.type = 'button';
      botHeadBtn.className = 'routine-chip-btn' + (step.valorant_bot_head_scale ? ' is-active' : '');
      botHeadBtn.textContent = 'BOT HEAD';
      botHeadBtn.dataset.customSfx = '1';
      botHeadBtn.title = 'Lock target size to VALORANT Range bot head (0.105m radius)';

      sizeSlider.addEventListener('input', () => {
        const v = Math.min(1.5, Math.max(0.35, parseFloat(sizeSlider.value) || 1.0));
        step.target_size_scale = v;
        step.valorant_bot_head_scale = false;
        setRangeFill(sizeSlider);
        botHeadBtn.classList.remove('is-active');
        updateSizeReadout();
        markRoutineDirty();
      });

      botHeadBtn.addEventListener('click', () => {
        step.valorant_bot_head_scale = !step.valorant_bot_head_scale;
        playUiSfx(step.valorant_bot_head_scale ? 'toggle_on' : 'toggle_off');
        botHeadBtn.classList.toggle('is-active', step.valorant_bot_head_scale);
        updateSizeReadout();
        markRoutineDirty();
      });

      sizeRow.append(sizeSlider, botHeadBtn);
      sizeBox.append(sizeTop, sizeRow);

      controls.append(durBox, sizeBox);

      // Optional bottom extras row (mode-specific options + Custom tuning)
      const extras = document.createElement('div');
      extras.className = 'routine-step-extras';

      const countLim = ROUTINE_COUNT_LIMITS[step.mode];
      if (countLim) {
        const [cMin, cMax, cTitle] = countLim;
        const wrap = document.createElement('label');
        wrap.className = 'routine-extra-field';
        wrap.textContent = cTitle;
        const num = document.createElement('input');
        num.type = 'number';
        num.min = String(cMin);
        num.max = String(cMax);
        num.step = '1';
        num.value = String(Math.min(cMax, Math.max(cMin, Math.round(effectiveStepParams.target_count ?? cMin))));
        num.addEventListener('change', () => {
          const p = ensureStepCustomParams(step, modeList);
          const v = Math.min(cMax, Math.max(cMin, parseInt(num.value, 10) || cMin));
          p.target_count = v;
          num.value = String(v);
          markRoutineDirty();
        });
        wrap.appendChild(num);
        extras.appendChild(wrap);
      }

      if (step.mode === 'Gridshot') {
        const gWrap = document.createElement('label');
        gWrap.className = 'routine-extra-field';
        gWrap.textContent = 'Grid';
        const gSel = document.createElement('select');
        [4, 5, 6].forEach((gs) => {
          const opt = document.createElement('option');
          opt.value = String(gs);
          opt.textContent = `${gs}\u00D7${gs}`;
          gSel.appendChild(opt);
        });
        gSel.value = String(effectiveStepParams.grid_size || 4);
        gSel.addEventListener('change', () => {
          const p = ensureStepCustomParams(step, modeList);
          p.grid_size = parseInt(gSel.value, 10) || 4;
          markRoutineDirty();
        });
        gWrap.appendChild(gSel);
        extras.appendChild(gWrap);

        const boxWrap = document.createElement('label');
        boxWrap.className = 'routine-extra-field';
        boxWrap.textContent = 'Box (m)';
        const boxIn = document.createElement('input');
        boxIn.type = 'number';
        boxIn.min = '0.8';
        boxIn.max = '7.5';
        boxIn.step = '0.2';
        boxIn.value = Number(effectiveStepParams.grid_box_size || 3.6).toFixed(1);
        boxIn.addEventListener('change', () => {
          const p = ensureStepCustomParams(step, modeList);
          const v = Math.min(7.5, Math.max(0.8, parseFloat(boxIn.value) || 3.6));
          p.grid_box_size = v;
          boxIn.value = v.toFixed(1);
          markRoutineDirty();
        });
        boxWrap.appendChild(boxIn);
        extras.appendChild(boxWrap);
      }

      if (['Tracking', 'HpTracking', 'Strafeshot', 'TargetSwitching'].includes(step.mode)) {
        const pWrap = document.createElement('label');
        pWrap.className = 'routine-extra-field';
        pWrap.textContent = 'Pattern';
        const pSel = document.createElement('select');
        for (const pat of patternList) {
          const opt = document.createElement('option');
          opt.value = pat.id;
          opt.textContent = pat.label;
          pSel.appendChild(opt);
        }
        pSel.value = effectiveStepParams.tracking_pattern || 'SmoothRandom';
        pSel.addEventListener('change', () => {
          const p = ensureStepCustomParams(step, modeList);
          p.tracking_pattern = pSel.value;
          markRoutineDirty();
        });
        pWrap.appendChild(pSel);
        extras.appendChild(pWrap);
      }

      if (step.mode === 'HpTracking') {
        const trigWrap = document.createElement('label');
        trigWrap.className = 'routine-extra-field';
        trigWrap.textContent = 'Trigger';
        const trigSel = document.createElement('select');
        [
          ['false', 'Hover'],
          ['true', 'Hold Click'],
        ].forEach(([val, lbl]) => {
          const opt = document.createElement('option');
          opt.value = val;
          opt.textContent = lbl;
          trigSel.appendChild(opt);
        });
        trigSel.value = effectiveStepParams.hp_hold_to_fire ? 'true' : 'false';
        trigSel.addEventListener('change', () => {
          const p = ensureStepCustomParams(step, modeList);
          p.hp_hold_to_fire = trigSel.value === 'true';
          markRoutineDirty();
        });
        trigWrap.appendChild(trigSel);
        extras.appendChild(trigWrap);

        const regenBtn = document.createElement('button');
        regenBtn.type = 'button';
        let regenOn = Boolean(effectiveStepParams.hp_regen_enabled);
        regenBtn.className = 'routine-chip-btn' + (regenOn ? ' is-active' : '');
        regenBtn.dataset.customSfx = '1';
        regenBtn.textContent = regenOn ? 'HP Regen: ON' : 'HP Regen: OFF';
        regenBtn.addEventListener('click', () => {
          const p = ensureStepCustomParams(step, modeList);
          regenOn = !p.hp_regen_enabled;
          p.hp_regen_enabled = regenOn;
          playUiSfx(regenOn ? 'toggle_on' : 'toggle_off');
          regenBtn.classList.toggle('is-active', regenOn);
          regenBtn.textContent = regenOn ? 'HP Regen: ON' : 'HP Regen: OFF';
          markRoutineDirty();
        });
        extras.appendChild(regenBtn);
      }

      if (step.mode === 'Strafeshot') {
        const bobBtn = document.createElement('button');
        bobBtn.type = 'button';
        let bobOn = Number(effectiveStepParams.strafe_vertical_bob || 0) > 0.1;
        bobBtn.className = 'routine-chip-btn' + (bobOn ? ' is-active' : '');
        bobBtn.dataset.customSfx = '1';
        bobBtn.textContent = bobOn ? 'Vertical Bob: ON' : 'Vertical Bob: OFF';
        bobBtn.addEventListener('click', () => {
          const p = ensureStepCustomParams(step, modeList);
          bobOn = !(Number(p.strafe_vertical_bob || 0) > 0.1);
          p.strafe_vertical_bob = bobOn ? 0.35 : 0.0;
          playUiSfx(bobOn ? 'toggle_on' : 'toggle_off');
          bobBtn.classList.toggle('is-active', bobOn);
          bobBtn.textContent = bobOn ? 'Vertical Bob: ON' : 'Vertical Bob: OFF';
          markRoutineDirty();
        });
        extras.appendChild(bobBtn);
      }

      if (step.difficulty === 'Custom') {
        if (['Tracking', 'HpTracking', 'TargetSwitching', 'Strafeshot', 'RandomChaos'].includes(step.mode)) {
          const sWrap = document.createElement('label');
          sWrap.className = 'routine-extra-field';
          sWrap.textContent = 'Speed (m/s)';
          const sIn = document.createElement('input');
          sIn.type = 'number';
          sIn.min = '0.5';
          sIn.max = '9.0';
          sIn.step = '0.2';
          sIn.value = Number(effectiveStepParams.target_speed || 3.4).toFixed(1);
          sIn.addEventListener('change', () => {
            const p = ensureStepCustomParams(step, modeList);
            const v = Math.min(9.0, Math.max(0.5, parseFloat(sIn.value) || 3.4));
            p.target_speed = v;
            sIn.value = v.toFixed(1);
            markRoutineDirty();
          });
          sWrap.appendChild(sIn);
          extras.appendChild(sWrap);
        }

        if (['Flick', 'Spidershot', 'Microshot', 'ReflexShot'].includes(step.mode)) {
          const aWrap = document.createElement('label');
          aWrap.className = 'routine-extra-field';
          aWrap.textContent = 'Max Angle (\u00B0)';
          const aIn = document.createElement('input');
          aIn.type = 'number';
          aIn.min = '5';
          aIn.max = '50';
          aIn.step = '2';
          aIn.value = String(Math.round(Number(effectiveStepParams.angular_range_deg || 30)));
          aIn.addEventListener('change', () => {
            const p = ensureStepCustomParams(step, modeList);
            const v = Math.min(50, Math.max(5, parseFloat(aIn.value) || 30));
            p.angular_range_deg = v;
            aIn.value = String(Math.round(v));
            markRoutineDirty();
          });
          aWrap.appendChild(aIn);
          extras.appendChild(aWrap);
        }

        if (step.mode === 'HpTracking') {
          const tWrap = document.createElement('label');
          tWrap.className = 'routine-extra-field';
          tWrap.textContent = 'TTK (s)';
          const tIn = document.createElement('input');
          tIn.type = 'number';
          tIn.min = '0.35';
          tIn.max = '2.50';
          tIn.step = '0.05';
          tIn.value = Number(effectiveStepParams.hp_ttk_secs || 0.9).toFixed(2);
          tIn.addEventListener('change', () => {
            const p = ensureStepCustomParams(step, modeList);
            const v = Math.min(2.5, Math.max(0.35, parseFloat(tIn.value) || 0.9));
            p.hp_ttk_secs = v;
            tIn.value = v.toFixed(2);
            markRoutineDirty();
          });
          tWrap.appendChild(tIn);
          extras.appendChild(tWrap);
        }

        if (['ReflexShot', 'RandomChaos'].includes(step.mode)) {
          const lWrap = document.createElement('label');
          lWrap.className = 'routine-extra-field';
          lWrap.textContent = 'Lifetime (s)';
          const lIn = document.createElement('input');
          lIn.type = 'number';
          lIn.min = '0.40';
          lIn.max = '2.20';
          lIn.step = '0.05';
          lIn.value = Number(effectiveStepParams.target_lifetime_secs || 0.9).toFixed(2);
          lIn.addEventListener('change', () => {
            const p = ensureStepCustomParams(step, modeList);
            const v = Math.min(2.2, Math.max(0.4, parseFloat(lIn.value) || 0.9));
            p.target_lifetime_secs = v;
            lIn.value = v.toFixed(2);
            markRoutineDirty();
          });
          lWrap.appendChild(lIn);
          extras.appendChild(lWrap);
        }
      }

      if (extras.children.length > 0) {
        card.append(head, controls, extras);
      } else {
        card.append(head, controls);
      }
      frag.appendChild(card);
    });

    el.routineStepsList.replaceChildren(frag);
    updateRoutineDurationSummary();
  }

  function renderRoutinesSection(ts, status) {
    const routines = Array.isArray(ts.routines) ? ts.routines : [];
    const activeId = ts.active_routine_id || (routines[0] ? routines[0].id : '');
    el.routinesCount.textContent = String(routines.length);

    const listSig = routines
      .map((r) => {
        const secs = (r.steps || []).reduce((acc, st) => acc + (Number(st.duration_secs) || 0), 0);
        const stepKey = (r.steps || [])
          .map((st) => `${st.mode}:${st.difficulty}:${Math.round(st.duration_secs)}:${st.valorant_bot_head_scale ? 'h' : Number(st.target_size_scale || 1).toFixed(2)}`)
          .join(',');
        return `${r.id}\0${r.name}\0${Math.round(secs)}\0${stepKey}`;
      })
      .join('\n');

    if (lastRoutinesListSig !== listSig) {
      lastRoutinesListSig = listSig;
      const frag = document.createDocumentFragment();
      for (const r of routines) {
        const btn = document.createElement('button');
        btn.type = 'button';
        btn.className = 'profile-item' + (r.id === activeId ? ' is-selected' : '');
        btn.dataset.id = r.id;
        btn.setAttribute('role', 'option');
        btn.setAttribute('aria-selected', r.id === activeId ? 'true' : 'false');

        const info = document.createElement('div');
        info.className = 'profile-item-info';

        const name = document.createElement('div');
        name.className = 'profile-item-name';
        name.textContent = r.name;

        const totalSecs = (r.steps || []).reduce((acc, st) => acc + (Number(st.duration_secs) || 0), 0);
        const sub = document.createElement('div');
        sub.className = 'profile-item-sub mono';
        sub.textContent = `${(r.steps || []).length} stage${(r.steps || []).length === 1 ? '' : 's'} \u2022 ${formatDurationLabel(totalSecs)}`;

        info.append(name, sub);
        btn.appendChild(info);
        frag.appendChild(btn);
      }
      el.routineList.replaceChildren(frag);
    } else {
      for (const btn of el.routineList.children) {
        const sel = btn.dataset.id === activeId;
        btn.classList.toggle('is-selected', sel);
        btn.setAttribute('aria-selected', sel ? 'true' : 'false');
      }
    }

    el.btnRoutineCopy.disabled = !activeId;
    el.btnRoutineDelete.disabled = routines.length <= 1 || !activeId;

    const selected = routines.find((r) => r.id === activeId) || routines[0] || null;
    const switchedRoutine = (selected ? selected.id : null) !== routineDraftId;
    if (selected && (switchedRoutine || !routineDirty)) {
      routineDraft = cloneRoutine(selected);
      routineDraftId = selected.id;
      routineDirty = false;
      syncRoutineDirtyUi();
      if (document.activeElement !== el.inputRoutineName) {
        el.inputRoutineName.value = routineDraft.name;
      }
      if (document.activeElement !== el.inputRoutineDesc) {
        el.inputRoutineDesc.value = routineDraft.description;
      }
      renderRoutineStepsEditor(ts);
    } else if (!selected) {
      routineDraft = null;
      routineDraftId = null;
      syncRoutineDirtyUi();
      renderRoutineStepsEditor(ts);
    }

    if (status) {
      el.routineStatus.textContent = status.text;
      el.routineStatus.className = status.is_error ? 'status-text is-error' : 'status-text';
    } else {
      el.routineStatus.textContent = '';
      el.routineStatus.className = 'status-text';
    }
  }

  function renderTrainingSetup(s) {
    const ts = s.training_setup;
    const a = s.active_profile;
    const showRoutines = Boolean(ts.routines_tab);
    el.tabSetupSingle.classList.toggle('is-active', !showRoutines);
    el.tabSetupRoutines.classList.toggle('is-active', showRoutines);
    el.setupSingleView.classList.toggle('hidden', showRoutines);
    el.setupRoutinesView.classList.toggle('hidden', !showRoutines);
    if (showRoutines) {
      renderRoutinesSection(ts, s.status);
      return;
    }
    ensureModeCards(ts.modes);

    const activeInfo = ts.modes.find((m) => m.id === ts.mode) || ts.modes[0];
    el.setupModeTitle.textContent = ts.mode_name.toUpperCase();
    if (activeInfo) {
      el.setupModeCategory.textContent = activeInfo.category;
      el.setupModeGuide.textContent = activeInfo.plain_guide;
    }
    el.setupProfileSummary.textContent = `${a.name} \u2022 ${formatSensSummary(a)}`;

    if (uiNodes.modeCards) {
      for (const item of uiNodes.modeCards) {
        const active = item.mode === ts.mode;
        item.card.classList.toggle('is-selected', active);
        item.card.setAttribute('aria-pressed', active ? 'true' : 'false');
        if (item.pill) item.pill.classList.toggle('hidden', !active);
      }
    }

    for (const btn of uiNodes.diffBtns) {
      btn.classList.toggle('is-active', btn.getAttribute('data-diff') === ts.difficulty);
    }

    for (const btn of uiNodes.durBtns) {
      const dur = parseFloat(btn.getAttribute('data-dur'));
      btn.classList.toggle('is-active', Math.abs(dur - ts.duration_secs) < 0.5);
    }

    const ep = ts.effective_params;
    const isBotHead = Boolean(ts.valorant_bot_head_scale);
    if (el.btnSetupBotHead) {
      el.btnSetupBotHead.classList.toggle('is-active', isBotHead);
      el.btnSetupBotHead.setAttribute('aria-pressed', isBotHead ? 'true' : 'false');
    }
    if (document.activeElement !== el.setupSizeSlider) {
      el.setupSizeSlider.value = ts.target_size_scale.toFixed(2);
      setRangeFill(el.setupSizeSlider);
      el.setupSizeVal.textContent = isBotHead
        ? 'BOT HEAD SIZE (VALORANT)'
        : `${Number(el.setupSizeSlider.value).toFixed(2)}x (${ep.target_radius.toFixed(2)}m)`;
    } else if (isBotHead) {
      el.setupSizeVal.textContent = 'BOT HEAD SIZE (VALORANT)';
    }

    if (Array.isArray(ts.patterns) && ts.patterns.length > 0 && el.optPattern.options.length !== ts.patterns.length) {
      const frag = document.createDocumentFragment();
      for (const pat of ts.patterns) {
        const opt = document.createElement('option');
        opt.value = pat.id;
        opt.textContent = pat.label;
        frag.appendChild(opt);
      }
      el.optPattern.replaceChildren(frag);
    }

    const countLimits = {
      StaticClicking: [1, 10, 'SHOTS ON SCREEN'],
      Gridshot: [1, 6, 'ACTIVE DOTS'],
      HpTracking: [1, 5, 'ACTIVE TARGETS'],
      Strafeshot: [1, 6, 'ACTIVE TARGETS'],
      TargetSwitching: [2, 8, 'ACTIVE TARGETS'],
      Microshot: [1, 3, 'CLUSTER TARGETS'],
      RandomChaos: [1, 10, 'CHAOS TARGETS'],
    }[ts.mode];

    const showCount = Boolean(countLimits);
    const showGrid = ts.mode === 'Gridshot';
    const showHp = ts.mode === 'HpTracking';
    const showPattern = ['Tracking', 'HpTracking', 'Strafeshot', 'TargetSwitching'].includes(ts.mode);
    const showStrafeBob = ts.mode === 'Strafeshot';

    el.setupModeOptions.classList.toggle(
      'hidden',
      !(showCount || showGrid || showHp || showPattern || showStrafeBob)
    );
    el.optRowCount.classList.toggle('hidden', !showCount);
    if (countLimits) {
      const [cMin, cMax, cLabel] = countLimits;
      el.optCountLabel.textContent = cLabel;
      el.optCountSlider.min = String(cMin);
      el.optCountSlider.max = String(cMax);
      if (document.activeElement !== el.optCountSlider) {
        el.optCountSlider.value = String(ep.target_count);
        setRangeFill(el.optCountSlider);
      }
      el.optCountVal.textContent = String(ep.target_count);
    }

    el.optRowGridSize.classList.toggle('hidden', !showGrid);
    el.optRowGridBox.classList.toggle('hidden', !showGrid);
    if (showGrid) {
      for (const btn of uiNodes.gridSizeBtns) {
        btn.classList.toggle('is-active', Number(btn.getAttribute('data-grid')) === ep.grid_size);
      }
      if (document.activeElement !== el.optBoxSlider) {
        el.optBoxSlider.value = ep.grid_box_size.toFixed(1);
        setRangeFill(el.optBoxSlider);
      }
      el.optBoxVal.textContent = `${ep.grid_box_size.toFixed(1)} m`;
    }

    el.optRowHpTrigger.classList.toggle('hidden', !showHp);
    el.optRowHpRegen.classList.toggle('hidden', !showHp);
    if (showHp) {
      for (const btn of uiNodes.hpTriggerBtns) {
        const isHold = btn.getAttribute('data-hold') === 'true';
        btn.classList.toggle('is-active', isHold === ep.hp_hold_to_fire);
      }
      setSwitchState(el.swHpRegen, ep.hp_regen_enabled);
    }

    el.optRowPattern.classList.toggle('hidden', !showPattern);
    if (showPattern && document.activeElement !== el.optPattern) {
      el.optPattern.value = ep.tracking_pattern;
    }

    el.optRowStrafeBob.classList.toggle('hidden', !showStrafeBob);
    if (showStrafeBob) {
      const bobActive = ep.strafe_vertical_bob > 0.1;
      for (const btn of uiNodes.strafeBobBtns) {
        const wantsBob = parseFloat(btn.getAttribute('data-bob')) > 0.1;
        btn.classList.toggle('is-active', wantsBob === bobActive);
      }
    }

    const isCustom = ts.difficulty === 'Custom';
    const hasSpeed = ['Tracking', 'HpTracking', 'TargetSwitching', 'Strafeshot', 'RandomChaos'].includes(ts.mode);
    const hasAngle = ['Flick', 'Spidershot', 'Microshot', 'ReflexShot'].includes(ts.mode);
    const hasTtk = ts.mode === 'HpTracking';
    const hasLifetime = ['ReflexShot', 'RandomChaos'].includes(ts.mode);

    el.setupCustomBox.classList.toggle('hidden', !isCustom);
    el.customRowSpeed.classList.toggle('hidden', !(isCustom && hasSpeed));
    el.customRowAngle.classList.toggle('hidden', !(isCustom && hasAngle));
    el.customRowTtk.classList.toggle('hidden', !(isCustom && hasTtk));
    el.customRowLifetime.classList.toggle('hidden', !(isCustom && hasLifetime));

    const cp = ts.custom_params;
    if (document.activeElement !== el.customSpeed) el.customSpeed.value = cp.target_speed.toFixed(1);
    if (document.activeElement !== el.customAngle) el.customAngle.value = String(Math.round(cp.angular_range_deg));
    if (document.activeElement !== el.customTtk) el.customTtk.value = cp.hp_ttk_secs.toFixed(2);
    if (document.activeElement !== el.customLifetime) el.customLifetime.value = cp.target_lifetime_secs.toFixed(2);

    if (s.settings) {
      if (el.swGateLmb) setSwitchState(el.swGateLmb, s.settings.session_require_lmb_start);
      if (el.swResumeCountdown) setSwitchState(el.swResumeCountdown, s.settings.session_countdown_on_resume);
    }
  }

  function addSubStatCard(container, label, value, accentClass) {
    const box = document.createElement('div');
    box.className = 'kpi-box';
    const lbl = document.createElement('div');
    lbl.className = 'kpi-label';
    lbl.textContent = label;
    const val = document.createElement('div');
    val.className = 'kpi-value mono' + (accentClass ? ' ' + accentClass : '');
    val.textContent = value;
    box.appendChild(lbl);
    box.appendChild(val);
    container.appendChild(box);
  }

  const SVG_NS = 'http://www.w3.org/2000/svg';

  function renderSparklineSvg(svgEl, values, strokeColor, emptyText, minVal, maxVal) {
    const vb = svgEl.getAttribute('viewBox') || '0 0 320 72';
    const [, , w, h] = vb.split(' ').map(Number);
    const padX = 8;
    const padY = 8;
    let sp = svgEl._spark;
    if (!sp) {
      svgEl.textContent = '';
      const guide = document.createElementNS(SVG_NS, 'line');
      guide.setAttribute('stroke', '#302442');
      guide.setAttribute('stroke-width', '1');
      guide.setAttribute('stroke-dasharray', '3 3');

      const area = document.createElementNS(SVG_NS, 'polygon');
      area.setAttribute('fill-opacity', '0.14');

      const poly = document.createElementNS(SVG_NS, 'polyline');
      poly.setAttribute('fill', 'none');
      poly.setAttribute('stroke-width', '2');
      poly.setAttribute('stroke-linecap', 'round');
      poly.setAttribute('stroke-linejoin', 'round');

      const dotsG = document.createElementNS(SVG_NS, 'g');
      const empty = document.createElementNS(SVG_NS, 'text');
      empty.setAttribute('text-anchor', 'middle');
      empty.setAttribute('fill', '#8B7FA8');
      empty.setAttribute('font-size', '11');

      svgEl.append(guide, area, poly, dotsG, empty);
      sp = { guide, area, poly, dotsG, empty, dots: [], lastGeomKey: '' };
      svgEl._spark = sp;
    }

    const geomKey = `${w}|${h}|${strokeColor}`;
    if (sp.lastGeomKey !== geomKey) {
      sp.lastGeomKey = geomKey;
      sp.guide.setAttribute('x1', String(padX));
      sp.guide.setAttribute('y1', String(h / 2));
      sp.guide.setAttribute('x2', String(w - padX));
      sp.guide.setAttribute('y2', String(h / 2));
      sp.area.setAttribute('fill', strokeColor);
      sp.poly.setAttribute('stroke', strokeColor);
      sp.empty.setAttribute('x', String(w / 2));
      sp.empty.setAttribute('y', String(h / 2 + 4));
    }

    if (!values || values.length === 0) {
      sp.guide.style.display = 'none';
      sp.area.style.display = 'none';
      sp.poly.style.display = 'none';
      sp.dotsG.style.display = 'none';
      sp.empty.style.display = '';
      sp.empty.textContent = emptyText;
      return;
    }

    sp.empty.style.display = 'none';
    sp.guide.style.display = '';
    sp.dotsG.style.display = '';

    const innerW = w - padX * 2;
    const innerH = h - padY * 2;
    let lo = minVal != null ? minVal : values[0];
    let hiRaw = maxVal != null ? maxVal : values[0];
    if (minVal == null || maxVal == null) {
      for (let i = 1; i < values.length; i++) {
        const v = values[i];
        if (minVal == null && v < lo) lo = v;
        if (maxVal == null && v > hiRaw) hiRaw = v;
      }
    }
    const span = Math.max(1e-3, hiRaw - lo);

    let lineStr = '';
    let firstX = 0;
    let lastX = 0;
    for (let idx = 0; idx < values.length; idx++) {
      const v = values[idx];
      const x = values.length === 1
        ? w / 2
        : padX + (idx / (values.length - 1)) * innerW;
      const norm = Math.min(1, Math.max(0, (v - lo) / span));
      const y = padY + (1 - norm) * innerH;
      const xs = x.toFixed(1);
      const ys = y.toFixed(1);
      if (idx === 0) firstX = xs;
      lastX = xs;
      lineStr += (idx === 0 ? '' : ' ') + xs + ',' + ys;

      let dot = sp.dots[idx];
      if (!dot) {
        dot = document.createElementNS(SVG_NS, 'circle');
        sp.dots.push(dot);
        sp.dotsG.appendChild(dot);
      }
      dot.style.display = '';
      dot.setAttribute('cx', xs);
      dot.setAttribute('cy', ys);
      dot.setAttribute('r', idx === values.length - 1 ? '3.5' : '2.3');
      dot.setAttribute('fill', idx === values.length - 1 ? '#F5D0FE' : strokeColor);
    }
    for (let i = values.length; i < sp.dots.length; i++) {
      sp.dots[i].style.display = 'none';
    }

    if (values.length >= 2) {
      const baseY = (h - 2).toFixed(1);
      sp.poly.setAttribute('points', lineStr);
      sp.poly.style.display = '';
      sp.area.setAttribute('points', `${firstX},${baseY} ${lineStr} ${lastX},${baseY}`);
      sp.area.style.display = '';
    } else {
      sp.poly.style.display = 'none';
      sp.area.style.display = 'none';
    }
  }

  function addDeltaChip(container, text, tone) {
    const chip = document.createElement('span');
    chip.className = 'delta-chip' + (tone ? ' ' + tone : '');
    chip.textContent = text;
    container.appendChild(chip);
  }

  function renderResults(s) {
    const a = s.active_profile;
    const rr = s.routine_report;
    if (rr) {
      el.resultsTitle.textContent = `${rr.routine_name.toUpperCase()} \u2014 ${rr.step_count} STEPS`;
      el.resultsProfileBadge.textContent = `${rr.profile_name} \u2022 ${formatSensSummary(a)}`;
      el.resScore.textContent = rr.total_score.toLocaleString();
      el.resDurationNote.textContent = `${formatDurationLabel(rr.total_duration_secs)} routine`;
      el.resPbBadge.classList.add('hidden');

      el.resAccLabel.textContent = 'OVERALL ACCURACY';
      el.resAcc.textContent = `${rr.overall_accuracy_pct.toFixed(1)}%`;
      el.resAccSub.textContent = 'Mean routine precision';
      el.resHitsLabel.textContent = 'TOTAL HITS / MISSES';
      el.resHits.textContent = `${rr.total_hits} / ${rr.total_misses}`;
      el.resHitsSub.textContent = `${rr.step_count} completed steps`;
      el.resRtLabel.textContent = 'AVG REACTION';
      el.resRt.textContent = rr.avg_reaction_ms != null ? `${Math.round(rr.avg_reaction_ms)} ms` : '-- ms';
      el.resRtSub.textContent = rr.best_reaction_ms != null ? `Best: ${Math.round(rr.best_reaction_ms)} ms` : 'Best: -- ms';

      el.resultsBottomGrid.classList.add('hidden');
      el.resRoutineSection.classList.remove('hidden');
      el.resRoutineMeta.textContent = `${rr.step_count} STEPS \u2022 ${formatDurationLabel(rr.total_duration_secs)}`;

      const frag = document.createDocumentFragment();
      for (const st of (rr.steps || [])) {
        const card = document.createElement('div');
        card.className = 'routine-res-step';

        const head = document.createElement('div');
        head.className = 'routine-res-step-head';

        const title = document.createElement('div');
        title.className = 'routine-res-step-title';
        title.textContent = `Step ${st.step_index + 1}: ${st.mode_name} (${st.difficulty_label})`;

        const score = document.createElement('span');
        score.className = 'mono';
        score.style.cssText = 'font-size:12px;font-weight:800;color:var(--lavender);';
        score.textContent = `${st.score.toLocaleString()} pts`;

        head.append(title, score);

        const meta1 = document.createElement('div');
        meta1.className = 'routine-res-step-meta';
        meta1.textContent = `${st.accuracy_pct.toFixed(1)}% \u2022 ${st.hits}/${st.misses} hits \u2022 ${Math.round(st.elapsed_secs)}s`;

        const meta2 = document.createElement('div');
        meta2.className = 'routine-res-step-meta';
        meta2.textContent = st.avg_reaction_ms != null
          ? `Avg RT ${Math.round(st.avg_reaction_ms)} ms \u2022 ${st.targets_per_sec.toFixed(2)} tg/s`
          : `${st.avg_angular_error_deg.toFixed(2)}\u00B0 err \u2022 ${st.targets_per_sec.toFixed(2)} tg/s`;

        card.append(head, meta1, meta2);
        frag.appendChild(card);
      }
      el.resRoutineSteps.replaceChildren(frag);
      return;
    }

    el.resRoutineSection.classList.add('hidden');
    el.resRoutineSteps.textContent = '';
    el.resultsBottomGrid.classList.remove('hidden');

    const sess = s.session;
    el.resultsTitle.textContent = `${sess.mode_name.toUpperCase()} \u2014 ${sess.difficulty_label.toUpperCase()}`;
    el.resultsProfileBadge.textContent = `${sess.profile_name} \u2022 ${formatSensSummary(a)}`;
    el.resScore.textContent = sess.score.toLocaleString();
    el.resDurationNote.textContent = `${Math.round(sess.duration_secs)}s session`;
    el.resPbBadge.classList.toggle('hidden', !(sess.personal_best && sess.personal_best.is_new_best_score));

    if (sess.mode === 'Tracking') {
      el.resAccLabel.textContent = 'TIME ON TARGET';
      el.resAcc.textContent = `${sess.time_on_target_pct.toFixed(1)}%`;
      el.resAccSub.textContent = 'Continuous tracking ratio';
      el.resHitsLabel.textContent = 'ON-TARGET TICKS';
      el.resHits.textContent = String(sess.hits);
      el.resHitsSub.textContent = `${sess.elapsed_secs.toFixed(1)}s tracked`;
      el.resRtLabel.textContent = 'AVG ANGULAR ERROR';
      el.resRt.textContent = `${sess.avg_angular_error_deg.toFixed(2)}\u00B0`;
      el.resRtSub.textContent = 'Mean crosshair offset';
    } else if (sess.mode === 'HpTracking') {
      el.resAccLabel.textContent = 'TIME ON TARGET';
      el.resAcc.textContent = `${sess.time_on_target_pct.toFixed(1)}%`;
      el.resAccSub.textContent = 'Continuous tracking ratio';
      el.resHitsLabel.textContent = 'ELIMINATIONS';
      el.resHits.textContent = String(sess.hits);
      el.resHitsSub.textContent = `${sess.elapsed_secs.toFixed(1)}s session`;
      el.resRtLabel.textContent = 'AVG TIME TO KILL';
      el.resRt.textContent = sess.avg_reaction_ms != null ? `${Math.round(sess.avg_reaction_ms)} ms` : '-- ms';
      el.resRtSub.textContent = sess.best_reaction_ms != null ? `Fastest: ${Math.round(sess.best_reaction_ms)} ms` : 'Fastest: -- ms';
    } else {
      el.resAccLabel.textContent = 'ACCURACY';
      el.resAcc.textContent = `${sess.accuracy_pct.toFixed(1)}%`;
      el.resAccSub.textContent = 'Precision target hit rate';
      el.resHitsLabel.textContent = 'HITS / MISSES';
      el.resHits.textContent = `${sess.hits} / ${sess.misses}`;
      el.resHitsSub.textContent = `${sess.hits + sess.misses} total shots fired`;
      el.resRtLabel.textContent = 'AVG REACTION';
      el.resRt.textContent = sess.avg_reaction_ms != null ? `${Math.round(sess.avg_reaction_ms)} ms` : '-- ms';
      el.resRtSub.textContent = sess.best_reaction_ms != null ? `Best: ${Math.round(sess.best_reaction_ms)} ms` : 'Best: -- ms';
    }

    el.resBreakdownTitle.textContent = `${sess.mode_name.toUpperCase()} BREAKDOWN`;
    const isTrackStyle = sess.mode === 'Tracking' || sess.mode === 'HpTracking';
    el.resTpsBadge.textContent = isTrackStyle
      ? `${sess.avg_angular_error_deg.toFixed(2)}\u00B0 avg err`
      : `${sess.targets_per_sec.toFixed(2)} targets/s`;

    el.resModeSubgrid.textContent = '';
    if (sess.mode === 'Flick' || sess.mode === 'Spidershot') {
      addSubStatCard(el.resModeSubgrid, 'Avg Flick Angle', `${sess.avg_flick_angle_deg.toFixed(1)}\u00B0`, 'is-violet');
      addSubStatCard(
        el.resModeSubgrid,
        'Overshoot / Short',
        `${sess.overshoot_pct.toFixed(0)}% / ${sess.undershoot_pct.toFixed(0)}%`,
        'is-lavender'
      );
    } else if (sess.mode === 'Tracking' || sess.mode === 'HpTracking') {
      addSubStatCard(el.resModeSubgrid, 'Tracking Stability', `${sess.tracking_stability_pct.toFixed(1)}%`, 'is-violet');
      addSubStatCard(el.resModeSubgrid, 'Avg Angular Error', `${sess.avg_angular_error_deg.toFixed(2)}\u00B0`, 'is-lavender');
    } else if (sess.mode === 'TargetSwitching') {
      addSubStatCard(el.resModeSubgrid, 'Transition Efficiency', `${sess.transition_efficiency_pct.toFixed(1)}%`, 'is-violet');
      addSubStatCard(el.resModeSubgrid, 'Avg Switch Time', sess.avg_switch_time_ms != null ? `${Math.round(sess.avg_switch_time_ms)} ms` : '--', 'is-lavender');
    } else if (sess.mode === 'ReflexShot' || sess.mode === 'RandomChaos') {
      addSubStatCard(el.resModeSubgrid, 'Expired Orbs', String(sess.expired_count || 0), 'is-violet');
      addSubStatCard(el.resModeSubgrid, 'Targets / Min', sess.targets_per_min.toFixed(1), 'is-lavender');
    } else {
      addSubStatCard(el.resModeSubgrid, 'Targets / Min', sess.targets_per_min.toFixed(1), 'is-violet');
      addSubStatCard(el.resModeSubgrid, 'Best Reaction', sess.best_reaction_ms != null ? `${Math.round(sess.best_reaction_ms)} ms` : '--', 'is-lavender');
    }

    el.resPbSummary.textContent = sess.personal_best
      ? `PB: ${sess.personal_best.best_score.toLocaleString()} pts (${sess.personal_best.best_accuracy_pct.toFixed(1)}%)`
      : 'PB: --';

    el.resDeltaRow.textContent = '';
    if (sess.comparison) {
      const c = sess.comparison;
      const sd = c.score_delta;
      addDeltaChip(el.resDeltaRow, `${sd >= 0 ? '+' : ''}${sd} Score vs prev`, sd > 0 ? 'is-pos' : sd < 0 ? 'is-neg' : '');
      const ad = c.accuracy_delta_pct;
      addDeltaChip(el.resDeltaRow, `${ad >= 0 ? '+' : ''}${ad.toFixed(1)}% Acc vs prev`, ad > 0.05 ? 'is-pos' : ad < -0.05 ? 'is-neg' : '');
      if (c.reaction_delta_ms != null) {
        const rd = Math.round(c.reaction_delta_ms);
        addDeltaChip(el.resDeltaRow, `${rd >= 0 ? '+' : ''}${rd} ms RT vs prev`, rd < 0 ? 'is-pos' : rd > 0 ? 'is-neg' : '');
      }
    } else {
      addDeltaChip(el.resDeltaRow, 'Baseline run recorded — complete another to compare!', '');
    }

    const modeTrendVals = (sess.mode_trend || []).map((t) => t.accuracy_pct);
    renderSparklineSvg(el.resTrendSvg, modeTrendVals, '#D946EF', 'No prior runs yet', 0, 100);
    el.resSaveNote.textContent = sess.save_error
      ? 'Could not save session to history.'
      : 'Saved to your session history';
  }

  function renderDiagnostics(d) {
    if (!d || !el.diagFps) return;
    el.diagGpuLabel.textContent = d.gpu_label || 'Detecting graphics...';
    el.diagFps.textContent = d.fps > 0 ? `${Math.round(d.fps)}` : '--';
    el.diagAvgFps.textContent = d.avg_fps > 0 ? `${Math.round(d.avg_fps)}` : '--';
    el.diagFrameMs.textContent = d.frame_ms > 0 ? `${d.frame_ms.toFixed(2)} ms` : '-- ms';
    el.diagInputMs.textContent = d.input_latency_ms > 0 ? `~${d.input_latency_ms.toFixed(1)} ms` : '-- ms';
    el.diagRam.textContent = d.ram_mb > 0 ? `${d.ram_mb.toFixed(0)} MB` : '-- MB';
    if (el.diagFpsSvg) {
      renderSparklineSvg(el.diagFpsSvg, d.fps_history || [], '#A855F7', 'Measuring FPS...', 0, null);
    }
  }

  function renderHistory(s) {
    const h = s.history;
    if (!h) return;

    const modes = (s.training_setup && Array.isArray(s.training_setup.modes)) ? s.training_setup.modes : [];
    if (modes.length > 0 && el.histFilterMode.options.length !== modes.length + 1) {
      const frag = document.createDocumentFragment();
      const allOpt = document.createElement('option');
      allOpt.value = '';
      allOpt.textContent = 'All Modes';
      frag.appendChild(allOpt);
      for (const m of modes) {
        const opt = document.createElement('option');
        opt.value = m.id;
        opt.textContent = m.display_name;
        frag.appendChild(opt);
      }
      el.histFilterMode.replaceChildren(frag);
    }
    el.histFilterMode.value = h.filter_mode || '';

    const profiles = Array.isArray(s.profiles) ? s.profiles : [];
    const profileFilterSig = profiles.map((p) => `${p.id}\0${p.name}`).join('\n');
    if (el.histFilterProfile._sig !== profileFilterSig) {
      el.histFilterProfile._sig = profileFilterSig;
      const frag = document.createDocumentFragment();
      const allP = document.createElement('option');
      allP.value = '';
      allP.textContent = 'All Profiles';
      frag.appendChild(allP);
      for (const p of profiles) {
        const opt = document.createElement('option');
        opt.value = p.id;
        opt.textContent = p.name;
        frag.appendChild(opt);
      }
      el.histFilterProfile.replaceChildren(frag);
    }
    el.histFilterProfile.value = h.filter_profile_id || '';

    const firstRow = h.sessions.length > 0 ? h.sessions[0] : null;
    const histSig = [
      h.total_sessions,
      h.filter_mode || '',
      h.filter_profile_id || '',
      h.personal_bests.length,
      h.sessions.length,
      firstRow ? firstRow.session_id : '',
      firstRow ? firstRow.score : 0,
      el.histTableBody.childElementCount,
    ].join('|');
    if (lastHistoryRenderSig === histSig) {
      return;
    }
    lastHistoryRenderSig = histSig;

    el.histCountPill.textContent = `${h.total_sessions} RUN${h.total_sessions === 1 ? '' : 'S'}`;

    if (h.personal_bests.length === 0) {
      const emptyCard = document.createElement('div');
      emptyCard.className = 'pb-card';
      const mEl = document.createElement('div');
      mEl.className = 'pb-card-mode';
      mEl.textContent = 'No Records Yet';
      const metaEl = document.createElement('div');
      metaEl.className = 'pb-card-meta';
      metaEl.textContent = 'Finish a session to set a personal best.';
      emptyCard.append(mEl, metaEl);
      el.histPbStrip.replaceChildren(emptyCard);
    } else {
      const pbFrag = document.createDocumentFragment();
      for (const pb of h.personal_bests) {
        const card = document.createElement('div');
        card.className = 'pb-card';
        const rtTxt = pb.best_avg_reaction_ms != null ? `${Math.round(pb.best_avg_reaction_ms)} ms` : '--';

        const modeEl = document.createElement('div');
        modeEl.className = 'pb-card-mode';
        modeEl.textContent = pb.mode_name;

        const scoreEl = document.createElement('div');
        scoreEl.className = 'pb-card-score mono';
        scoreEl.textContent = pb.best_score.toLocaleString();

        const metaEl = document.createElement('div');
        metaEl.className = 'pb-card-meta mono';
        metaEl.textContent = `Best Acc ${pb.best_accuracy_pct.toFixed(1)}% \u2022 Best RT ${rtTxt} \u2022 ${pb.session_count}x`;

        card.append(modeEl, scoreEl, metaEl);
        pbFrag.appendChild(card);
      }
      el.histPbStrip.replaceChildren(pbFrag);
    }

    const trendVals = (h.trend || []).map((t) => t.accuracy_pct);
    if (trendVals.length > 0) {
      const latest = trendVals[trendVals.length - 1];
      el.histTrendSummary.textContent = `Latest ${latest.toFixed(1)}% (${trendVals.length} runs)`;
    } else {
      el.histTrendSummary.textContent = 'No runs';
    }
    renderSparklineSvg(el.histTrendSvg, trendVals, '#D946EF', 'Play a few runs to see your trend', 0, 100);

    el.histEmptyNote.classList.toggle('hidden', h.sessions.length > 0);
    const rowsFrag = document.createDocumentFragment();
    for (const row of h.sessions) {
      const tr = document.createElement('tr');
      const rtStr = row.avg_reaction_ms != null ? `${Math.round(row.avg_reaction_ms)} ms` : '--';

      const tdDate = document.createElement('td');
      tdDate.className = 'mono';
      tdDate.style.color = 'var(--secondary)';
      tdDate.style.fontSize = '11.5px';
      tdDate.textContent = row.timestamp_label;

      const tdMode = document.createElement('td');
      const strongMode = document.createElement('strong');
      strongMode.textContent = row.mode_name;
      const diffBadge = document.createElement('span');
      diffBadge.className = 'mode-cat-tag';
      diffBadge.style.marginLeft = '6px';
      diffBadge.textContent = row.difficulty_label;
      tdMode.append(strongMode, diffBadge);

      const tdProfile = document.createElement('td');
      tdProfile.textContent = row.profile_name;

      const tdScore = document.createElement('td');
      tdScore.className = 'mono';
      const strongScore = document.createElement('strong');
      strongScore.textContent = row.score.toLocaleString();
      tdScore.appendChild(strongScore);
      if (row.is_pb) {
        const pbSpan = document.createElement('span');
        pbSpan.className = 'pb-pill';
        pbSpan.style.marginLeft = '6px';
        pbSpan.textContent = 'PB';
        tdScore.appendChild(pbSpan);
      }

      const tdAcc = document.createElement('td');
      tdAcc.className = 'mono';
      tdAcc.textContent = `${row.accuracy_pct.toFixed(1)}%`;

      const tdRt = document.createElement('td');
      tdRt.className = 'mono';
      tdRt.textContent = rtStr;

      const tdPace = document.createElement('td');
      tdPace.className = 'mono';
      tdPace.textContent = `${row.targets_per_sec.toFixed(2)}/s`;

      tr.append(tdDate, tdMode, tdProfile, tdScore, tdAcc, tdRt, tdPace);
      rowsFrag.appendChild(tr);
    }
    el.histTableBody.replaceChildren(rowsFrag);
  }

  function renderGameOptions(games, selectedGameId) {
    if (Array.isArray(games) && games.length > 0) {
      if (el.selectGame.options.length !== games.length) {
        const frag = document.createDocumentFragment();
        for (const g of games) {
          const opt = document.createElement('option');
          opt.value = g.id;
          opt.textContent = g.display_name;
          frag.appendChild(opt);
        }
        el.selectGame.replaceChildren(frag);
      }
      if (el.convSrcGame && el.convSrcGame.options.length !== games.length) {
        const srcFrag = document.createDocumentFragment();
        const dstFrag = document.createDocumentFragment();
        for (const g of games) {
          const optSrc = document.createElement('option');
          optSrc.value = g.id;
          optSrc.textContent = g.display_name;
          srcFrag.appendChild(optSrc);
          if (!g.is_direct_cm360) {
            const optDst = document.createElement('option');
            optDst.value = g.id;
            optDst.textContent = g.display_name;
            dstFrag.appendChild(optDst);
          }
        }
        el.convSrcGame.replaceChildren(srcFrag);
        if (el.convDstGame) el.convDstGame.replaceChildren(dstFrag);
      }
    }
    if (selectedGameId) {
      el.selectGame.value = selectedGameId;
    }
  }

  function renderProfileList(s) {
    el.profilesCount.textContent = String(s.profiles.length);

    const listSig = s.profiles
      .map((p) => `${p.id}\0${p.name}\0${p.game_name}\0${p.is_active ? 1 : 0}`)
      .join('\n');

    if (lastProfilesRenderSig !== listSig) {
      lastProfilesRenderSig = listSig;
      const frag = document.createDocumentFragment();
      for (const p of s.profiles) {
        const btn = document.createElement('button');
        btn.type = 'button';
        btn.className = 'profile-item' + (p.id === s.selected_id ? ' is-selected' : '');
        btn.dataset.id = p.id;
        btn.setAttribute('role', 'option');
        btn.setAttribute('aria-selected', p.id === s.selected_id ? 'true' : 'false');

        const info = document.createElement('div');
        info.className = 'profile-item-info';

        const name = document.createElement('div');
        name.className = 'profile-item-name';
        name.textContent = p.name;

        const sub = document.createElement('div');
        sub.className = 'profile-item-sub';
        sub.textContent = p.game_name;

        info.append(name, sub);
        btn.appendChild(info);

        if (p.is_active) {
          const star = document.createElement('span');
          star.className = 'active-star-badge';
          star.textContent = '\u2605 ACTIVE';
          btn.appendChild(star);
        }

        frag.appendChild(btn);
      }
      el.profileList.replaceChildren(frag);
    } else {
      for (const btn of el.profileList.children) {
        const sel = btn.dataset.id === s.selected_id;
        btn.classList.toggle('is-selected', sel);
        btn.setAttribute('aria-selected', sel ? 'true' : 'false');
      }
    }

    el.btnProfileCopy.disabled = !s.selected_id;
    el.btnProfileDelete.disabled = s.profiles.length <= 1 || !s.selected_id;
  }

  function configureSensitivityControl(d, shouldSyncValue) {
    const isDirect = d.use_direct_cm360 || d.game_id === 'GenericCm360';
    if (isDirect) {
      el.sensTitle.textContent = 'DIRECT 360\u00B0 DISTANCE';
      el.sensSubtitle.textContent = 'Physical mouse travel distance (cm) for one full 360\u00B0 turn.';
      el.inputSensNum.min = '5';
      el.inputSensNum.max = '200';
      el.inputSensNum.step = 'any';

      el.inputSensSlider.min = '5';
      el.inputSensSlider.max = '120';
      el.inputSensSlider.step = '0.25';
      el.sliderMinLabel.textContent = '5 cm';
      el.sliderMidLabel.textContent = '62.5 cm';
      el.sliderMaxLabel.textContent = '120 cm';

      if (shouldSyncValue) {
        el.inputSensNum.value = formatCleanFloat(d.cm_360, 4);
        el.inputSensSlider.value = String(Math.min(120, Math.max(5, d.cm_360)));
      }
    } else {
      const maxSlider = d.slider_max || 5.0;
      const step = d.game_id === 'MinecraftJava' ? '1' : '0.005';
      el.sensTitle.textContent = 'IN-GAME SENSITIVITY';
      el.sensSubtitle.textContent = 'Fine-tune using the slider or direct numeric entry.';
      el.inputSensNum.min = '0.0001';
      el.inputSensNum.max = '200';
      el.inputSensNum.step = d.game_id === 'MinecraftJava' ? 'any' : 'any';

      el.inputSensSlider.min = d.game_id === 'MinecraftJava' ? '1' : '0.01';
      el.inputSensSlider.max = String(maxSlider);
      el.inputSensSlider.step = step;
      el.sliderMinLabel.textContent = el.inputSensSlider.min;
      el.sliderMidLabel.textContent = (maxSlider * 0.5).toFixed(d.game_id === 'MinecraftJava' ? 0 : 2);
      el.sliderMaxLabel.textContent = maxSlider.toFixed(d.game_id === 'MinecraftJava' ? 0 : 2);

      if (shouldSyncValue) {
        el.inputSensNum.value = d.game_id === 'MinecraftJava'
          ? formatCleanFloat(d.game_sensitivity, 2)
          : formatCleanFloat(d.game_sensitivity, 5);
        el.inputSensSlider.value = String(Math.min(maxSlider, Math.max(0.01, d.game_sensitivity)));
      }
    }
    updateSliderTrackFill();
  }

  function renderValidation(v) {
    if (!v) {
      return;
    }

    if (v.error) {
      el.teleBanner.textContent = `Error: ${v.error}`;
      el.teleBanner.className = 'validation-banner is-error';
    } else if (v.warnings && v.warnings.length > 0) {
      el.teleBanner.textContent = `Warning: ${v.warnings.join(' ')}`;
      el.teleBanner.className = 'validation-banner is-warning';
    } else {
      el.teleBanner.className = 'validation-banner hidden';
      el.teleBanner.textContent = '';
    }

    el.btnApplyActive.disabled = !v.valid;
    if (el.btnProfilesArenaCta) {
      el.btnProfilesArenaCta.disabled = !v.valid;
    }
  }

  function renderParityBox(boxEl, badgeEl, listEl, fixAllBtn, ignoreAllBtn, resetBtn, parity) {
    if (!boxEl || !badgeEl || !listEl || !parity) return;
    const ok = Boolean(parity.optimal);
    const ignoredCount = Number(parity.ignored_count) || 0;
    const issues = Array.isArray(parity.issues) ? parity.issues : [];
    const paritySig = [
      ok ? 1 : 0,
      ignoredCount,
      parity.summary || '',
      issues.map((i) => `${i.title}\0${i.detail}\0${i.fix_key || ''}\0${i.fix_label || ''}`).join('\n'),
    ].join('|');
    if (boxEl._lastParitySig === paritySig) return;
    boxEl._lastParitySig = paritySig;

    boxEl.classList.toggle('is-ok', ok);
    boxEl.classList.toggle('is-warn', !ok);
    const count = issues.length;
    badgeEl.textContent = ok
      ? (ignoredCount > 0 ? `OK (${ignoredCount} IGNORED)` : 'CHECK OK')
      : `${count} NOTICE${count === 1 ? '' : 'S'}`;
    if (fixAllBtn) {
      const hasAnyFix = !ok && issues.some((item) => Boolean(item.fix_key));
      fixAllBtn.classList.toggle('hidden', !hasAnyFix);
    }
    if (ignoreAllBtn) {
      ignoreAllBtn.classList.toggle('hidden', ok || count === 0);
    }
    if (resetBtn) {
      resetBtn.classList.toggle('hidden', ignoredCount === 0);
    }

    const frag = document.createDocumentFragment();
    if (ok) {
      const p = document.createElement('div');
      p.className = 'parity-item is-ok-msg';
      p.textContent = parity.summary;
      frag.appendChild(p);
    } else {
      for (const item of issues) {
        const row = document.createElement('div');
        row.className = 'parity-item parity-item-row';

        const copy = document.createElement('div');
        copy.style.flex = '1';
        copy.style.minWidth = '0';
        const title = document.createElement('strong');
        title.textContent = `${item.title}:`;
        const desc = document.createTextNode(` ${item.detail}`);
        copy.append(title, desc);
        row.appendChild(copy);

        const actions = document.createElement('div');
        actions.className = 'parity-row-actions';
        if (item.fix_key) {
          const btn = document.createElement('button');
          btn.type = 'button';
          btn.className = 'btn-secondary parity-fix-btn';
          btn.dataset.fixKey = item.fix_key;
          btn.textContent = item.fix_label || 'FIX';
          actions.appendChild(btn);
        }
        const ignKey = item.fix_key || item.title;
        if (ignKey) {
          const ignBtn = document.createElement('button');
          ignBtn.type = 'button';
          ignBtn.className = 'btn-secondary parity-ignore-btn';
          ignBtn.dataset.ignoreKey = ignKey;
          ignBtn.title = 'Ignore this warning';
          ignBtn.setAttribute('aria-label', 'Ignore this warning');
          ignBtn.textContent = '\u00D7';
          actions.appendChild(ignBtn);
        }
        if (actions.children.length > 0) {
          row.appendChild(actions);
        }
        frag.appendChild(row);
      }
    }
    listEl.replaceChildren(frag);
  }

  let lastConvTabActive = null;

  function applyLoadoutTabUi(tabName) {
    const valid = ['sensitivity', 'crosshair', 'arena', 'converter'].includes(tabName)
      ? tabName
      : 'sensitivity';
    activeLoadoutTab = valid;
    if (el.tabProfilesEditor) el.tabProfilesEditor.classList.toggle('is-active', valid === 'sensitivity');
    if (el.tabLoadoutCrosshair) el.tabLoadoutCrosshair.classList.toggle('is-active', valid === 'crosshair');
    if (el.tabLoadoutArena) el.tabLoadoutArena.classList.toggle('is-active', valid === 'arena');
    if (el.tabProfilesConverter) el.tabProfilesConverter.classList.toggle('is-active', valid === 'converter');

    const inWorkspace = valid === 'sensitivity' || valid === 'converter';
    if (el.loadoutProfilesWorkspace) {
      el.loadoutProfilesWorkspace.classList.toggle('hidden', !inWorkspace);
      el.loadoutProfilesWorkspace.classList.toggle('is-converter-full', valid === 'converter');
    }
    if (el.loadoutProfilesSidebar) {
      el.loadoutProfilesSidebar.classList.toggle('hidden', valid === 'converter');
    }
    if (el.profilesEditorView) el.profilesEditorView.classList.toggle('hidden', valid !== 'sensitivity');
    if (el.profilesConverterView) el.profilesConverterView.classList.toggle('hidden', valid !== 'converter');
    if (el.loadoutCrosshairView) el.loadoutCrosshairView.classList.toggle('hidden', valid !== 'crosshair');
    if (el.loadoutArenaView) el.loadoutArenaView.classList.toggle('hidden', valid !== 'arena');
    return valid;
  }

  function renderProfilesTabContent(s, tab) {
    if (!s) return;
    if (tab === 'sensitivity') {
      renderProfileList(s);
      renderGameOptions(s.games, s.draft ? s.draft.game_id : null);

      if (s.draft) {
        draftLocal = { ...s.draft };
        if (el.valoImportBar) {
          el.valoImportBar.classList.toggle('hidden', s.draft.game_id !== 'Valorant');
        }
        if (s.draft.id !== lastProfileSelectedId) {
          lastProfileSelectedId = s.draft.id;
          profileNameDirty = false;
        }

        if ((s.sync_inputs && !profileNameDirty) || (!profileNameDirty && document.activeElement !== el.inputName)) {
          el.inputName.value = s.draft.name;
        }

        const shouldSyncSens =
          s.sync_inputs ||
          (document.activeElement !== el.inputSensNum && document.activeElement !== el.inputSensSlider);
        configureSensitivityControl(s.draft, shouldSyncSens);

        if (el.inputDpi && (s.sync_inputs || document.activeElement !== el.inputDpi)) {
          el.inputDpi.value = String(s.draft.dpi || 800);
        }
        if (el.profCm360) {
          el.profCm360.textContent = Number.isFinite(s.draft.cm_360) && s.draft.cm_360 > 0
            ? `${s.draft.cm_360.toFixed(2)} cm`
            : '--';
        }
        if (el.profEdpi) {
          const direct = s.draft.use_direct_cm360 || s.draft.game_id === 'GenericCm360';
          el.profEdpi.textContent = direct
            ? 'Direct 360\u00B0'
            : (Number.isFinite(s.draft.edpi) && s.draft.edpi > 0 ? String(Math.round(s.draft.edpi)) : '--');
        }
      }

      renderValidation(s.validation);
      renderParityBox(
        el.profilesParityBox,
        el.profilesParityBadge,
        el.profilesParityList,
        el.btnProfilesParityFixAll,
        el.btnProfilesParityIgnoreAll,
        el.btnProfilesParityReset,
        s.parity_check,
      );
      return;
    }

    if (tab === 'crosshair') {
      if (s.settings) renderCrosshairControls(s.settings);
      return;
    }

    if (tab === 'arena') {
      if (s.settings) renderArenaControls(s.settings);
      return;
    }

    if (tab === 'converter') {
      renderGameOptions(s.games, s.draft ? s.draft.game_id : null);
      const conv = s.converter;
      if (!conv) return;
      if (el.convSrcGame) el.convSrcGame.value = conv.src_game;
      if (el.convDstGame) el.convDstGame.value = conv.dst_game;
      if (el.convSrcSens && (s.sync_inputs || document.activeElement !== el.convSrcSens)) {
        el.convSrcSens.value = conv.src_game === 'MinecraftJava'
          ? formatCleanFloat(conv.src_sens, 2)
          : formatCleanFloat(conv.src_sens, 6);
      }
      if (el.convSrcDpi && (s.sync_inputs || document.activeElement !== el.convSrcDpi)) {
        el.convSrcDpi.value = String(conv.src_dpi);
      }
      if (el.convDstDpi && (s.sync_inputs || document.activeElement !== el.convDstDpi)) {
        el.convDstDpi.value = String(conv.dst_dpi);
      }
      if (el.btnConvSwap) el.btnConvSwap.disabled = conv.src_game === 'GenericCm360';
      if (el.convDstTitle) el.convDstTitle.textContent = `${conv.dst_game_name.toUpperCase()} SENSITIVITY`;
      if (el.convDstSens) {
        el.convDstSens.textContent = conv.dst_is_cubic_pct
          ? `${conv.dst_sens.toFixed(1)}%`
          : conv.dst_sens.toFixed(4);
      }
      if (el.convCm360) el.convCm360.textContent = `${conv.cm_360.toFixed(2)} cm`;
      if (el.convEdpi) el.convEdpi.textContent = String(Math.round(conv.edpi));
      if (el.convPace) el.convPace.textContent = conv.pace_label;
      if (el.convNote) el.convNote.textContent = conv.note || '';
      if (el.convWarn) {
        el.convWarn.textContent = conv.warning || '';
        el.convWarn.classList.toggle('hidden', !conv.warning);
      }

      for (const btn of uiNodes.convPairBtns) {
        btn.classList.toggle(
          'is-active',
          btn.getAttribute('data-src') === conv.src_game && btn.getAttribute('data-dst') === conv.dst_game,
        );
      }

      if (el.convMatrixGrid && Array.isArray(conv.equivalents)) {
        const convSig = conv.equivalents
          .map((eq) => `${eq.game_id}\0${eq.game_name}\0${eq.is_target ? 1 : 0}\0${eq.is_cubic_pct ? eq.sensitivity.toFixed(1) : eq.sensitivity.toFixed(4)}`)
          .join('\n');
        if (lastConvMatrixSig !== convSig) {
          lastConvMatrixSig = convSig;
          const existing = el.convMatrixGrid.children;
          const eqs = conv.equivalents;
          if (existing.length === eqs.length) {
            for (let i = 0; i < eqs.length; i++) {
              const eq = eqs[i];
              const btn = existing[i];
              const isTarget = Boolean(eq.is_target);
              btn.classList.toggle('is-target', isTarget);
              btn.dataset.dstGame = eq.game_id;
              const formatted = eq.is_cubic_pct ? `${eq.sensitivity.toFixed(1)}%` : eq.sensitivity.toFixed(4);
              const nameSpan = btn.firstElementChild;
              const valSpan = btn.lastElementChild;
              if (nameSpan && nameSpan.textContent !== eq.game_name) {
                nameSpan.textContent = eq.game_name;
              }
              if (valSpan && valSpan.textContent !== formatted) {
                valSpan.textContent = formatted;
              }
            }
          } else {
            const frag = document.createDocumentFragment();
            for (const eq of eqs) {
              const btn = document.createElement('button');
              btn.type = 'button';
              btn.className = `conv-matrix-btn${eq.is_target ? ' is-target' : ''}`;
              btn.dataset.dstGame = eq.game_id;
              const formatted = eq.is_cubic_pct ? `${eq.sensitivity.toFixed(1)}%` : eq.sensitivity.toFixed(4);
              const nameSpan = document.createElement('span');
              nameSpan.className = 'conv-matrix-name';
              nameSpan.textContent = eq.game_name;
              const valSpan = document.createElement('span');
              valSpan.className = 'conv-matrix-val mono';
              valSpan.textContent = formatted;
              btn.append(nameSpan, valSpan);
              frag.appendChild(btn);
            }
            el.convMatrixGrid.replaceChildren(frag);
          }
        }
      }
    }
  }

  function switchLoadoutTab(tabName) {
    const valid = applyLoadoutTabUi(tabName);
    if (state && state.screen === 'profiles') {
      renderProfilesTabContent(state, valid);
    }
  }

  function renderProfiles(s) {
    const conv = s.converter;
    const convActive = Boolean(conv && conv.tab_active);
    if (pendingLoadoutTab) {
      activeLoadoutTab = pendingLoadoutTab;
      pendingLoadoutTab = null;
      lastConvTabActive = convActive;
    } else if (conv) {
      if (lastConvTabActive !== null && convActive !== lastConvTabActive) {
        activeLoadoutTab = convActive ? 'converter' : 'sensitivity';
      } else if (convActive && activeLoadoutTab === 'sensitivity') {
        activeLoadoutTab = 'converter';
      }
      lastConvTabActive = convActive;
    }
    const activeTab = applyLoadoutTabUi(activeLoadoutTab);

    if (uiNodes.profilesArenaCta) {
      uiNodes.profilesArenaCta.textContent = s.opened_from_pause ? '\u25B6 APPLY & RESUME' : '\u25B6 ENTER ARENA';
    }

    if (s.status) {
      el.profilesStatus.textContent = s.status.text;
      el.profilesStatus.className = s.status.is_error ? 'status-text is-error' : 'status-text';
      if (el.convStatus) {
        el.convStatus.textContent = s.status.text;
        el.convStatus.className = s.status.is_error ? 'status-text is-error' : 'status-text';
      }
    } else {
      el.profilesStatus.textContent = '';
      el.profilesStatus.className = 'status-text';
      if (el.convStatus) {
        el.convStatus.textContent = '';
        el.convStatus.className = 'status-text';
      }
    }

    renderProfilesTabContent(s, activeTab);
  }

  function emitDraftUpdate() {
    if (!draftLocal) return;
    const isDirect = draftLocal.use_direct_cm360 || draftLocal.game_id === 'GenericCm360';
    const rawNum = parseFloat(el.inputSensNum.value);
    const validNum = Number.isFinite(rawNum) ? rawNum : 0.0;
    const rawDpi = el.inputDpi ? parseInt(el.inputDpi.value, 10) : draftLocal.dpi;
    const validDpi = Number.isFinite(rawDpi) && rawDpi > 0 ? rawDpi : (draftLocal.dpi || 800);
    const validFov = draftLocal.horizontal_fov || 103.0;

    if (isDirect) {
      draftLocal.cm_360 = validNum;
    } else {
      draftLocal.game_sensitivity = validNum;
    }
    draftLocal.dpi = validDpi;
    draftLocal.horizontal_fov = validFov;
    draftLocal.name = el.inputName.value;

    postIpc({
      type: 'update_profile_draft',
      id: draftLocal.id,
      name: draftLocal.name,
      game_id: draftLocal.game_id,
      game_sensitivity: draftLocal.game_sensitivity,
      cm_360: draftLocal.cm_360,
      dpi: validDpi,
      horizontal_fov: validFov,
      use_direct_cm360: isDirect,
    });
  }

  window.__aimritualsPerf = () => {};

  window.__aimritualsDiag = (diag) => {
    if (state && state.screen === 'settings' && activeSettingsTab === 'performance') {
      renderDiagnostics(diag);
    }
  };

  function applyUiScale(scalePercent) {
    const allowed = [50, 100, 150, 200, 300, 400];
    const pct = allowed.includes(scalePercent) ? scalePercent : 100;
    if (pct === lastUiScale) return;
    lastUiScale = pct;
    document.documentElement.style.zoom = pct === 100 ? '' : String(pct / 100);
    hidePerfTooltip();
  }

  function formatUiScaleLabel(scalePercent) {
    if (scalePercent === 100) return '1x (Default)';
    const mult = scalePercent / 100;
    return `${Number.isInteger(mult) ? mult : Number(mult.toFixed(2))}x`;
  }

  const PERF_TIPS = {
    presets: {
      title: 'Quality Presets',
      tier: 'is-high',
      tierLabel: 'Overall',
      cost: 'Overall Speed vs Visuals',
      apply: 'Applies Immediately',
      body: 'Quickly switches visual quality from maximum FPS (Potato) to full visual polish (Ultra). Start with Low or Medium if you want higher frame rates on integrated graphics.',
    },
    bg_cap: {
      title: 'Background FPS Limit (15 FPS)',
      tier: 'is-save',
      tierLabel: 'Power Save',
      cost: 'Battery & Heat Savings',
      apply: 'Applies Immediately',
      body: 'Automatically drops the frame rate to 15 FPS when AimRituals is minimized or Alt+Tabbed into another window to save battery and keep fans quiet.',
    },
    webview_low: {
      title: 'Menu Memory Saver',
      tier: 'is-save',
      tierLabel: 'Saves RAM',
      cost: 'Lower Memory vs Pause Speed',
      apply: 'Applies Immediately',
      body: 'Frees menu memory while you are inside the 3D arena. Keep OFF for instant pause menus; turn ON only on very low-RAM systems.',
    },
    telemetry: {
      title: 'Detailed Overlay Stats',
      tier: 'is-low',
      tierLabel: 'Low Impact',
      cost: 'Minimal CPU',
      apply: 'Applies Immediately',
      body: 'Measures live CPU and memory usage for the detailed F3 corner overlay. Turn OFF if you only care about FPS.',
    },
    gpu: {
      title: 'Graphics Card Selection',
      tier: 'is-high',
      tierLabel: 'Hardware',
      cost: 'Major FPS Difference',
      apply: 'Restart Required',
      body: 'Choose which graphics processor renders the arena. Pick Auto for your main card, Power Saving on battery, or High Performance on dual-GPU laptops.',
    },
    mt: {
      title: 'Multi-Core CPU Support',
      tier: 'is-high',
      tierLabel: 'CPU',
      cost: 'Overall Responsiveness',
      apply: 'Restart Required',
      body: 'Splits game work across multiple CPU cores for smoother performance. Leave ON unless troubleshooting on an older dual-core PC.',
    },
    threads: {
      title: 'CPU Thread Limit',
      tier: 'is-med',
      tierLabel: 'CPU',
      cost: 'Laptop Heat vs Speed',
      apply: 'Restart Required',
      body: 'Controls how many CPU threads the game may use. Auto gives balanced speed and heat management.',
    },
    msaa: {
      title: 'Edge Smoothing (MSAA)',
      tier: 'is-high',
      tierLabel: 'High Impact',
      cost: 'Graphics Speed vs Clean Edges',
      apply: 'Applies Immediately',
      body: 'Smooths stair-stepped edges on targets. Off gives peak FPS on integrated graphics; 2x adds light smoothing; 4x and 8x are best on dedicated GPUs.',
    },
    mesh: {
      title: 'Target Smoothness',
      tier: 'is-low',
      tierLabel: 'Low Impact',
      cost: 'Light Visual Detail',
      apply: 'Applies Immediately',
      body: 'Controls how round targets look up close. Low or Medium saves graphics work in multi-target modes; High looks smoothest.',
    },
    lighting: {
      title: 'Arena Lighting',
      tier: 'is-low',
      tierLabel: 'Low Impact',
      cost: 'Subtle Depth Shading',
      apply: 'Applies Immediately',
      body: 'Very Low disables shading for maximum brightness and FPS. Low, Medium, and High add clean lighting and depth.',
    },
    render_scale: {
      title: 'Render Resolution',
      tier: 'is-high',
      tierLabel: 'High Impact',
      cost: 'Sharpness vs FPS',
      apply: 'Applies Immediately',
      body: 'Scales internal 3D scene resolution (50%–100%) to boost FPS while keeping menus and your crosshair 100% sharp.',
    },
    latency: {
      title: 'Input Delay Balance',
      tier: 'is-med',
      tierLabel: 'Response',
      cost: 'Click Response vs Smoothness',
      apply: 'Restart Required',
      body: 'Controls how many frames prepare ahead. 1 (Snappy) lowers mouse delay on fast PCs; 2 is balanced; 3 smooths out frame spikes.',
    },
  };

  function hidePerfTooltip() {
    activePerfTipBtn = null;
    if (el.perfInfoTooltip) {
      el.perfInfoTooltip.classList.add('hidden');
      el.perfInfoTooltip.setAttribute('aria-hidden', 'true');
    }
  }

  function showPerfTooltip(trigger) {
    if (!trigger || !el.perfInfoTooltip) return;
    const key = trigger.getAttribute('data-perf-tip');
    const tip = PERF_TIPS[key];
    if (!tip) return;

    activePerfTipBtn = trigger;
    el.perfTipTitle.textContent = tip.title;
    el.perfTipBody.textContent = tip.body;
    el.perfTipCost.textContent = `Impact: ${tip.cost}`;
    el.perfTipApply.textContent = tip.apply;
    el.perfTipImpact.className = `perf-impact ${tip.tier}`;
    const barsSpan = document.createElement('span');
    barsSpan.className = 'impact-bars';
    barsSpan.append(document.createElement('i'), document.createElement('i'), document.createElement('i'));
    const labelSpan = document.createElement('span');
    labelSpan.textContent = tip.tierLabel;
    el.perfTipImpact.replaceChildren(barsSpan, labelSpan);

    const box = el.perfInfoTooltip;
    box.style.visibility = 'hidden';
    box.style.left = '0px';
    box.style.top = '0px';
    box.classList.remove('hidden');
    box.setAttribute('aria-hidden', 'false');

    const pxPerCss = Math.max(0.25, (lastUiScale || 100) / 100);
    const r0 = box.getBoundingClientRect();
    const tr = trigger.getBoundingClientRect();
    const tipW = r0.width;
    const tipH = r0.height;
    const pad = 10;
    const vw = window.innerWidth;
    const vh = window.innerHeight;

    let screenX = tr.right + 10;
    if (screenX + tipW + pad > vw) {
      screenX = tr.left - tipW - 10;
    }
    if (screenX < pad) {
      screenX = Math.max(pad, Math.min(vw - tipW - pad, tr.left));
    }
    let screenY = tr.top - 6;
    if (screenY + tipH + pad > vh) {
      screenY = Math.max(pad, vh - tipH - pad);
    }
    if (screenY < pad) screenY = pad;

    box.style.left = `${(screenX / pxPerCss).toFixed(1)}px`;
    box.style.top = `${(screenY / pxPerCss).toFixed(1)}px`;
    box.style.visibility = 'visible';
  }

  function updateSettings(patch) {
    postIpc({ type: 'update_settings', ...patch });
  }

  function applySettingsTabUi(tabName) {
    hidePerfTooltip();
    const valid = ['graphics', 'performance', 'audio', 'hud', 'about'].includes(tabName)
      ? tabName
      : 'graphics';
    activeSettingsTab = valid;
    for (const btn of uiNodes.settingsTabBtns) {
      btn.classList.toggle('is-active', btn.getAttribute('data-stab') === valid);
    }
    for (const panel of uiNodes.settingsTabPanels) {
      panel.classList.toggle('hidden', panel.id !== `stab-${valid}`);
    }
    return valid;
  }

  function switchSettingsTab(tabName) {
    const valid = applySettingsTabUi(tabName);
    if (state && state.screen === 'settings') {
      renderSettingsTabContent(state, valid);
    }
  }

  function renderCrosshairPreview(cfg) {
    const host = el.xhairPreviewCanvas;
    if (!host) return;
    const sig = [
      cfg.hud_visible ? 1 : 0,
      cfg.crosshair_style,
      cfg.crosshair_color || '',
      cfg.crosshair_opacity,
      cfg.crosshair_length_px,
      cfg.crosshair_thickness_px,
      cfg.crosshair_gap_px,
      cfg.crosshair_dot_size_px,
      cfg.crosshair_show_center_dot ? 1 : 0,
      cfg.crosshair_outline_enabled ? 1 : 0,
      cfg.crosshair_outline_thickness_px,
    ].join('|');
    if (lastXhairPreviewSig === sig) return;
    lastXhairPreviewSig = sig;
    host.textContent = '';

    if (!cfg.hud_visible) {
      const hiddenBadge = document.createElement('div');
      hiddenBadge.style.cssText = 'position:absolute;bottom:10px;right:12px;font-size:11px;color:var(--warning);font-family:var(--font-mono);';
      hiddenBadge.textContent = 'HUD Crosshair Hidden';
      host.appendChild(hiddenBadge);
      return;
    }

    const frag = document.createDocumentFragment();
    const color = cfg.crosshair_color || '#F5FAFF';
    const opacity = Math.min(1, Math.max(0.1, cfg.crosshair_opacity || 0.95));
    const len = Math.max(2, cfg.crosshair_length_px || 6);
    const thick = Math.max(1, cfg.crosshair_thickness_px || 2);
    const gap = Math.max(0, cfg.crosshair_gap_px ?? 4);
    const dotSize = Math.max(1, cfg.crosshair_dot_size_px || 3);
    const outlineCss = cfg.crosshair_outline_enabled
      ? `outline:${Math.max(1, Math.min(3, cfg.crosshair_outline_thickness_px || 1))}px solid rgba(8,5,15,${0.90 * opacity});`
      : '';
    const style = cfg.crosshair_style;

    function addBar(dx, dy, w, h, extra = '') {
      const bar = document.createElement('div');
      bar.style.cssText = `position:absolute;left:50%;top:50%;width:${w}px;height:${h}px;background:${color};opacity:${opacity};transform:translate(calc(-50% + ${dx}px), calc(-50% + ${dy}px));${outlineCss}${extra}`;
      frag.appendChild(bar);
    }

    const renderDot =
      ['dot', 'cross_dot', 'circle_dot'].includes(style)
      || (cfg.crosshair_show_center_dot && style !== 'cross');

    if (renderDot) {
      addBar(0, 0, dotSize, dotSize, 'border-radius:50%;');
    }

    if (['cross', 'cross_dot', 't_shape', 'circle_cross'].includes(style)) {
      const offset = gap + len * 0.5;
      addBar(-offset, 0, len, thick);
      addBar(offset, 0, len, thick);
      addBar(0, offset, thick, len);
      if (style !== 't_shape') {
        addBar(0, -offset, thick, len);
      }
    }

    if (['circle', 'circle_dot', 'circle_cross'].includes(style)) {
      const ringSize = Math.max(10, len * 2 + gap * 2);
      const ring = document.createElement('div');
      ring.style.cssText = `position:absolute;left:50%;top:50%;width:${ringSize}px;height:${ringSize}px;border:${Math.max(1, Math.min(5, thick))}px solid ${color};border-radius:50%;opacity:${opacity};transform:translate(-50%, -50%);${outlineCss}`;
      frag.appendChild(ring);
    }

    if (style === 'diamond') {
      const side = Math.max(10, len * 1.45 + gap * 1.35);
      const dia = document.createElement('div');
      dia.style.cssText = `position:absolute;left:50%;top:50%;width:${side}px;height:${side}px;border:${Math.max(1, Math.min(5, thick))}px solid ${color};opacity:${opacity};transform:translate(-50%, -50%) rotate(45deg);${outlineCss}`;
      frag.appendChild(dia);
    }

    if (style === 'chevron') {
      const diagProj = Math.max(1.5, len * 0.5 - thick * 0.25) * Math.SQRT1_2;
      const wL = document.createElement('div');
      wL.style.cssText = `position:absolute;left:50%;top:50%;width:${len}px;height:${thick}px;background:${color};opacity:${opacity};transform:translate(calc(-50% + ${-diagProj}px), calc(-50% + ${gap + diagProj}px)) rotate(-45deg);${outlineCss}`;
      const wR = document.createElement('div');
      wR.style.cssText = `position:absolute;left:50%;top:50%;width:${len}px;height:${thick}px;background:${color};opacity:${opacity};transform:translate(calc(-50% + ${diagProj}px), calc(-50% + ${gap + diagProj}px)) rotate(45deg);${outlineCss}`;
      frag.append(wL, wR);
    }
    host.appendChild(frag);
  }

  function renderArenaPreview(cfg) {
    const canvas = el.arenaPreviewCanvas;
    if (!canvas || !cfg) return;
    if (el.loadoutArenaView && el.loadoutArenaView.classList.contains('hidden')) return;

    const themeId = cfg.arena_theme || 'obsidian';
    const patternId = cfg.arena_pattern || 'grid_tiles';
    const encId = cfg.arena_enclosure || 'open_curb';
    const skyId = cfg.arena_sky || 'solid_theme';
    const targetId = cfg.arena_target_color || 'auto';
    const xhairColor = cfg.crosshair_color || '#F5FAFF';

    const rect = canvas.getBoundingClientRect();
    const cssW = Math.max(320, Math.round(rect.width) || 680);
    const cssH = Math.max(150, Math.round(rect.height) || 196);
    const dpr = Math.min(window.devicePixelRatio || 1, 2);

    const sig = [themeId, patternId, encId, skyId, targetId, xhairColor, cssW, cssH, dpr].join('|');
    if (lastArenaPreviewSig === sig) return;
    lastArenaPreviewSig = sig;

    const targetW = Math.round(cssW * dpr);
    const targetH = Math.round(cssH * dpr);
    if (canvas.width !== targetW || canvas.height !== targetH) {
      canvas.width = targetW;
      canvas.height = targetH;
    }

    const ctx = canvas.getContext('2d');
    if (!ctx) return;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);

    const palettes = {
      obsidian: {
        name: 'Obsidian',
        floor: '#141924',
        floorAlt: '#1B2231',
        wall: '#191F2D',
        wallAlt: '#21293C',
        ceiling: '#10141E',
        line: '#2E3B54',
        accent: '#38BDF8',
        skyZenith: '#0B101E',
        skyHorizon: '#1E2C48',
        isLight: false,
      },
      graybox_cool: {
        name: 'Cool Studio',
        floor: '#B2BAC4',
        floorAlt: '#A4ADB9',
        wall: '#C6CDD6',
        wallAlt: '#B6BFC9',
        ceiling: '#A2ABB8',
        line: '#8893A1',
        accent: '#2563EB',
        skyZenith: '#5486C6',
        skyHorizon: '#BCCDE6',
        isLight: true,
      },
      graybox_warm: {
        name: 'Warm Studio',
        floor: '#CCC3B6',
        floorAlt: '#BEB4A6',
        wall: '#DBD3C8',
        wallAlt: '#CDC3B5',
        ceiling: '#BCB3A7',
        line: '#988E81',
        accent: '#D97706',
        skyZenith: '#7698BC',
        skyHorizon: '#E0D6C6',
        isLight: true,
      },
      cyber_violet: {
        name: 'Cyber Violet',
        floor: '#0F0B19',
        floorAlt: '#161024',
        wall: '#171227',
        wallAlt: '#201836',
        ceiling: '#0C0915',
        line: '#36265C',
        accent: '#D946EF',
        skyZenith: '#0B0818',
        skyHorizon: '#301A54',
        isLight: false,
      },
    };
    const pal = palettes[themeId] || palettes.obsidian;

    const skies = {
      solid_theme: { name: 'Theme Sky', top: pal.skyZenith, bot: pal.skyHorizon, glow: pal.accent, glowAlpha: 0.14 },
      solid_obsidian: { name: 'Deep Night', top: '#090D18', bot: '#182238', glow: pal.accent, glowAlpha: 0.14 },
      solid_twilight: { name: 'Sunset Twilight', top: '#100B24', bot: '#36265C', glow: '#7C3AED', glowAlpha: 0.28 },
      solid_daylight: { name: 'Clear Daylight', top: '#4882BD', bot: '#CFE2F5', glow: '#BFDBFE', glowAlpha: 0.34 },
      solid_warm_dusk: { name: 'Warm Dusk', top: '#141936', bot: '#944C38', glow: '#F97316', glowAlpha: 0.30 },
    };
    const sky = skies[skyId] || skies.solid_theme;

    const targetPalettes = {
      neon_violet: { label: 'Neon Violet & Cyan', primary: '#D946EF', primaryHi: '#F5D0FE', secondary: '#06B6D4', secondaryHi: '#CFFAFE' },
      crimson_cobalt: { label: 'Crimson & Cobalt', primary: '#DC2626', primaryHi: '#FCA5A5', secondary: '#1D4ED8', secondaryHi: '#BFDBFE' },
      solar_amber: { label: 'Amber & Emerald', primary: '#F59E0B', primaryHi: '#FEF08A', secondary: '#10B981', secondaryHi: '#A7F3D0' },
    };
    const resolvedTargetKey = targetId === 'auto'
      ? (pal.isLight ? 'crimson_cobalt' : 'neon_violet')
      : (targetPalettes[targetId] ? targetId : 'neon_violet');
    const tPal = targetPalettes[resolvedTargetKey];

    const W = cssW;
    const H = cssH;
    const vx = W * 0.5;
    const hy = H * 0.56;
    const bx0 = W * 0.20;
    const bx1 = W * 0.80;
    const fy = H * 0.65;
    const cy = H * 0.20;
    const curbY = fy - H * 0.085;

    ctx.clearRect(0, 0, W, H);

    // 1. Sky backdrop (visible for OpenCurb and OpenVoid; obscured in Enclosed rooms).
    if (encId !== 'enclosed') {
      const skyGrad = ctx.createLinearGradient(0, 0, 0, fy + 18);
      skyGrad.addColorStop(0, sky.top);
      skyGrad.addColorStop(1, sky.bot);
      ctx.fillStyle = skyGrad;
      ctx.fillRect(0, 0, W, H);

      const glowGrad = ctx.createRadialGradient(vx, fy - 4, 8, vx, fy - 4, W * 0.52);
      ctx.save();
      ctx.globalAlpha = sky.glowAlpha;
      glowGrad.addColorStop(0, sky.glow);
      glowGrad.addColorStop(1, 'rgba(0,0,0,0)');
      ctx.fillStyle = glowGrad;
      ctx.fillRect(0, 0, W, H);
      ctx.restore();
    } else {
      ctx.fillStyle = pal.ceiling;
      ctx.fillRect(0, 0, W, H);
    }

    // Helper for floor polygon clip & pattern strokes.
    ctx.save();
    ctx.beginPath();
    ctx.moveTo(0, H);
    ctx.lineTo(W, H);
    ctx.lineTo(bx1, fy);
    ctx.lineTo(bx0, fy);
    ctx.closePath();
    ctx.clip();

    ctx.fillStyle = pal.floor;
    ctx.fillRect(0, fy, W, H - fy);

    const floorShade = ctx.createLinearGradient(0, fy, 0, H);
    floorShade.addColorStop(0, 'rgba(0,0,0,0.12)');
    floorShade.addColorStop(1, 'rgba(0,0,0,0.0)');
    ctx.fillStyle = floorShade;
    ctx.fillRect(0, fy, W, H - fy);

    if (patternId === 'checkerboard') {
      const rows = 7;
      const cols = 10;
      ctx.fillStyle = pal.floorAlt;
      for (let r = 0; r < rows; r += 1) {
        const z0 = Math.pow(r / rows, 1.85);
        const z1 = Math.pow((r + 1) / rows, 1.85);
        const y0 = fy + (H - fy) * z0;
        const y1 = fy + (H - fy) * z1;
        const lx0 = bx0 * (1 - z0);
        const rx0 = bx1 + (W - bx1) * z0;
        const lx1 = bx0 * (1 - z1);
        const rx1 = bx1 + (W - bx1) * z1;
        for (let c = 0; c < cols; c += 1) {
          if ((r + c) % 2 === 0) continue;
          const u0 = c / cols;
          const u1 = (c + 1) / cols;
          ctx.beginPath();
          ctx.moveTo(lx0 + (rx0 - lx0) * u0, y0);
          ctx.lineTo(lx0 + (rx0 - lx0) * u1, y0);
          ctx.lineTo(lx1 + (rx1 - lx1) * u1, y1);
          ctx.lineTo(lx1 + (rx1 - lx1) * u0, y1);
          ctx.closePath();
          ctx.fill();
        }
      }
    } else if (patternId === 'grid_tiles') {
      ctx.strokeStyle = pal.line;
      ctx.lineWidth = 1;
      for (let c = 1; c < 10; c += 1) {
        const u = c / 10;
        ctx.beginPath();
        ctx.moveTo(bx0 + (bx1 - bx0) * u, fy);
        ctx.lineTo(W * u, H);
        ctx.stroke();
      }
      for (let r = 1; r < 6; r += 1) {
        const z = Math.pow(r / 6, 1.85);
        const y = fy + (H - fy) * z;
        ctx.beginPath();
        ctx.moveTo(0, y);
        ctx.lineTo(W, y);
        ctx.stroke();
      }
    } else if (patternId === 'concrete_tiles') {
      ctx.strokeStyle = pal.line;
      ctx.globalAlpha = 0.48;
      ctx.lineWidth = 1;
      for (let c = 1; c < 5; c += 1) {
        const u = c / 5;
        ctx.beginPath();
        ctx.moveTo(bx0 + (bx1 - bx0) * u, fy);
        ctx.lineTo(W * u, H);
        ctx.stroke();
      }
      for (let r = 1; r < 4; r += 1) {
        const z = Math.pow(r / 4, 1.7);
        const y = fy + (H - fy) * z;
        ctx.beginPath();
        ctx.moveTo(0, y);
        ctx.lineTo(W, y);
        ctx.stroke();
      }
      ctx.fillStyle = pal.line;
      for (let i = 0; i < 42; i += 1) {
        const px = ((Math.sin(i * 19.31) * 0.5 + 0.5) * W);
        const py = fy + ((Math.sin(i * 47.13) * 0.5 + 0.5) * (H - fy));
        ctx.globalAlpha = 0.20;
        ctx.fillRect(px, py, 2, 1.5);
      }
      ctx.globalAlpha = 1;
    }
    ctx.restore();

    // 2. Room walls / low curb / void perimeter
    if (encId === 'enclosed') {
      // Back wall
      ctx.fillStyle = pal.wall;
      ctx.fillRect(bx0, cy, bx1 - bx0, fy - cy);

      // Left & right perspective walls
      ctx.fillStyle = pal.wallAlt;
      ctx.beginPath();
      ctx.moveTo(0, 0);
      ctx.lineTo(bx0, cy);
      ctx.lineTo(bx0, fy);
      ctx.lineTo(0, H);
      ctx.closePath();
      ctx.fill();

      ctx.beginPath();
      ctx.moveTo(W, 0);
      ctx.lineTo(bx1, cy);
      ctx.lineTo(bx1, fy);
      ctx.lineTo(W, H);
      ctx.closePath();
      ctx.fill();

      // Wall patterns (only on back wall cleanly for fast crispness)
      ctx.save();
      ctx.beginPath();
      ctx.rect(bx0, cy, bx1 - bx0, fy - cy);
      ctx.clip();
      if (patternId === 'grid_tiles' || patternId === 'concrete_tiles') {
        ctx.strokeStyle = pal.line;
        ctx.globalAlpha = patternId === 'concrete_tiles' ? 0.38 : 0.72;
        ctx.lineWidth = 1;
        const cols = patternId === 'concrete_tiles' ? 5 : 8;
        const rows = patternId === 'concrete_tiles' ? 2 : 4;
        for (let c = 1; c < cols; c += 1) {
          const x = bx0 + ((bx1 - bx0) * c) / cols;
          ctx.beginPath();
          ctx.moveTo(x, cy);
          ctx.lineTo(x, fy);
          ctx.stroke();
        }
        for (let r = 1; r < rows; r += 1) {
          const y = cy + ((fy - cy) * r) / rows;
          ctx.beginPath();
          ctx.moveTo(bx0, y);
          ctx.lineTo(bx1, y);
          ctx.stroke();
        }
      } else if (patternId === 'checkerboard') {
        ctx.fillStyle = pal.wallAlt;
        const cols = 8;
        const rows = 4;
        const cw = (bx1 - bx0) / cols;
        const ch = (fy - cy) / rows;
        for (let r = 0; r < rows; r += 1) {
          for (let c = 0; c < cols; c += 1) {
            if ((r + c) % 2 === 1) {
              ctx.fillRect(bx0 + c * cw, cy + r * ch, cw, ch);
            }
          }
        }
      }
      ctx.restore();

      // Room corner seams + subtle accent strip
      ctx.strokeStyle = pal.line;
      ctx.lineWidth = 1.25;
      ctx.strokeRect(bx0, cy, bx1 - bx0, fy - cy);
      ctx.strokeStyle = pal.accent;
      ctx.globalAlpha = 0.65;
      ctx.beginPath();
      ctx.moveTo(bx0, fy);
      ctx.lineTo(bx1, fy);
      ctx.stroke();
      ctx.globalAlpha = 1;
    } else if (encId === 'open_curb') {
      ctx.fillStyle = pal.wall;
      ctx.fillRect(bx0, curbY, bx1 - bx0, fy - curbY);

      ctx.fillStyle = pal.wallAlt;
      ctx.beginPath();
      ctx.moveTo(0, H - H * 0.14);
      ctx.lineTo(bx0, curbY);
      ctx.lineTo(bx0, fy);
      ctx.lineTo(0, H);
      ctx.closePath();
      ctx.fill();

      ctx.beginPath();
      ctx.moveTo(W, H - H * 0.14);
      ctx.lineTo(bx1, curbY);
      ctx.lineTo(bx1, fy);
      ctx.lineTo(W, H);
      ctx.closePath();
      ctx.fill();

      ctx.strokeStyle = pal.accent;
      ctx.lineWidth = 1.8;
      ctx.beginPath();
      ctx.moveTo(0, H - H * 0.14);
      ctx.lineTo(bx0, curbY);
      ctx.lineTo(bx1, curbY);
      ctx.lineTo(W, H - H * 0.14);
      ctx.stroke();
    } else {
      ctx.strokeStyle = pal.accent;
      ctx.lineWidth = 1.6;
      ctx.beginPath();
      ctx.moveTo(0, H);
      ctx.lineTo(bx0, fy);
      ctx.lineTo(bx1, fy);
      ctx.lineTo(W, H);
      ctx.stroke();
    }

    // 3. Dual target orbs with floor contact shadows & 3D specular shading
    const drawOrb = (ox, oy, rad, shY, fillColor, hiColor) => {
      ctx.save();
      ctx.fillStyle = 'rgba(0,0,0,0.30)';
      ctx.beginPath();
      ctx.ellipse(ox, shY, rad * 1.05, rad * 0.28, 0, 0, Math.PI * 2);
      ctx.fill();

      const grad = ctx.createRadialGradient(
        ox - rad * 0.34,
        oy - rad * 0.36,
        rad * 0.1,
        ox,
        oy,
        rad,
      );
      grad.addColorStop(0, hiColor);
      grad.addColorStop(0.32, fillColor);
      grad.addColorStop(1, '#080610');
      ctx.fillStyle = grad;
      ctx.beginPath();
      ctx.arc(ox, oy, rad, 0, Math.PI * 2);
      ctx.fill();
      ctx.restore();
    };

    const rPrimary = Math.max(12, H * 0.115);
    const rSecondary = Math.max(9, H * 0.088);
    drawOrb(W * 0.39, H * 0.49, rPrimary, H * 0.75, tPal.primary, tPal.primaryHi);
    drawOrb(W * 0.63, H * 0.52, rSecondary, H * 0.71, tPal.secondary, tPal.secondaryHi);

    // 4. Crisp miniature center reticle in user's crosshair color
    ctx.save();
    ctx.strokeStyle = xhairColor;
    ctx.fillStyle = xhairColor;
    ctx.globalAlpha = 0.85;
    ctx.lineWidth = 1.6;
    const cx = W * 0.5;
    const cyRet = H * 0.50;
    ctx.beginPath();
    ctx.moveTo(cx - 7, cyRet);
    ctx.lineTo(cx - 2.5, cyRet);
    ctx.moveTo(cx + 2.5, cyRet);
    ctx.lineTo(cx + 7, cyRet);
    ctx.moveTo(cx, cyRet - 7);
    ctx.lineTo(cx, cyRet - 2.5);
    ctx.moveTo(cx, cyRet + 2.5);
    ctx.lineTo(cx, cyRet + 7);
    ctx.stroke();
    ctx.beginPath();
    ctx.arc(cx, cyRet, 1.3, 0, Math.PI * 2);
    ctx.fill();
    ctx.restore();

    const patLabels = {
      pure_color: 'Solid',
      grid_tiles: 'Grid',
      checkerboard: 'Checker',
      concrete_tiles: 'Concrete',
    };
    const encLabels = {
      open_curb: 'Low Curb',
      open_void: 'Open Void',
      enclosed: 'Enclosed',
    };
    if (el.arenaPreviewMeta) {
      const skyPart = encId === 'enclosed' ? 'Closed Roof' : sky.name;
      el.arenaPreviewMeta.textContent =
        `${pal.name} \u2022 ${patLabels[patternId] || 'Grid'} \u2022 ${encLabels[encId] || 'Low Curb'} \u2022 ${skyPart}`;
    }
    if (el.arenaPreviewTargetPill) {
      el.arenaPreviewTargetPill.textContent =
        targetId === 'auto' ? `Auto (${tPal.label})` : tPal.label;
    }
  }

  function renderArenaControls(cfg) {
    if (!cfg) return;
    const populateArenaSelect = (selectEl, options) => {
      if (!selectEl) return;
      const frag = document.createDocumentFragment();
      for (const item of options) {
        const opt = document.createElement('option');
        opt.value = item.id;
        opt.textContent = item.label;
        frag.appendChild(opt);
      }
      selectEl.replaceChildren(frag);
    };
    if (Array.isArray(cfg.arena_themes) && cfg.arena_themes.length > 0) {
      const arenaKey = `${cfg.arena_themes.map((x) => x.id).join(',')}|${(cfg.arena_patterns || []).map((x) => x.id).join(',')}|${(cfg.arena_skies || []).map((x) => x.id).join(',')}`;
      if (lastArenaOptionsKey !== arenaKey) {
        lastArenaOptionsKey = arenaKey;
        populateArenaSelect(el.setArenaTheme, cfg.arena_themes);
        populateArenaSelect(el.setArenaPattern, cfg.arena_patterns || []);
        populateArenaSelect(el.setArenaSky, cfg.arena_skies || []);
      }
    }
    if (el.setArenaTheme && cfg.arena_theme) el.setArenaTheme.value = cfg.arena_theme;
    if (el.setArenaPattern && cfg.arena_pattern) el.setArenaPattern.value = cfg.arena_pattern;
    if (el.setArenaSky && cfg.arena_sky) el.setArenaSky.value = cfg.arena_sky;
    for (const btn of uiNodes.arenaEncBtns) {
      btn.classList.toggle('is-active', btn.getAttribute('data-enc') === (cfg.arena_enclosure || 'open_curb'));
    }
    const activeTargetColor = cfg.arena_target_color || 'auto';
    if (Array.isArray(uiNodes.targetThemeBtns)) {
      for (const btn of uiNodes.targetThemeBtns) {
        const isSel = btn.getAttribute('data-target-color') === activeTargetColor;
        btn.classList.toggle('is-active', isSel);
        btn.setAttribute('aria-pressed', isSel ? 'true' : 'false');
      }
    }
    renderArenaPreview(cfg);
  }

  function renderCrosshairControls(cfg) {
    if (!cfg) return;
    if (Array.isArray(cfg.crosshair_profiles) && cfg.crosshair_profiles.length > 0) {
      const xhairSig = cfg.crosshair_profiles.map((xp) => `${xp.id}\0${xp.name}\0${xp.style_label}`).join('\n');
      if (lastXhairProfilesSig !== xhairSig) {
        lastXhairProfilesSig = xhairSig;
        const frag = document.createDocumentFragment();
        cfg.crosshair_profiles.forEach((xp) => {
          const opt = document.createElement('option');
          opt.value = xp.id;
          opt.textContent = `${xp.name} (${xp.style_label})`;
          frag.appendChild(opt);
        });
        if (el.selectXhairProfile) el.selectXhairProfile.replaceChildren(frag);
      }
      if (el.selectXhairProfile) el.selectXhairProfile.value = cfg.crosshair_active_id;
      if (cfg.crosshair_active_id !== lastXhairProfileId) {
        lastXhairProfileId = cfg.crosshair_active_id;
        xhairNameDirty = false;
      }
      if (!xhairNameDirty && el.inputXhairName && document.activeElement !== el.inputXhairName) {
        el.inputXhairName.value = cfg.crosshair_active_name || '';
      }
      if (el.btnXhairDelete) el.btnXhairDelete.disabled = cfg.crosshair_profiles.length <= 1;
    }

    if (
      el.setXhairStyles
      && Array.isArray(cfg.crosshair_styles)
      && cfg.crosshair_styles.length > 0
      && el.setXhairStyles.children.length !== cfg.crosshair_styles.length
    ) {
      const frag = document.createDocumentFragment();
      cfg.crosshair_styles.forEach((st) => {
        const btn = document.createElement('button');
        btn.type = 'button';
        btn.className = 'seg-btn xhair-style-btn';
        btn.setAttribute('data-style', st.id);
        btn.textContent = st.label;
        frag.appendChild(btn);
      });
      el.setXhairStyles.replaceChildren(frag);
      uiNodes.xhairStyleBtns = Array.from(el.setXhairStyles.querySelectorAll('.xhair-style-btn'));
    }
    if (uiNodes.xhairStyleBtns) {
      for (const btn of uiNodes.xhairStyleBtns) {
        btn.classList.toggle('is-active', btn.getAttribute('data-style') === cfg.crosshair_style);
      }
    }

    const hexUpper = (cfg.crosshair_color || '#F5FAFF').toUpperCase();
    if (el.setXhairColor && document.activeElement !== el.setXhairColor) {
      el.setXhairColor.value = hexUpper;
    }
    if (el.valXhairHex) el.valXhairHex.textContent = hexUpper;
    for (const sw of uiNodes.swatchBtns) {
      sw.classList.toggle('is-active', (sw.getAttribute('data-color') || '').toUpperCase() === hexUpper);
    }

    if (el.swXhairDot) setSwitchState(el.swXhairDot, cfg.crosshair_show_center_dot);
    if (el.swXhairOutline) setSwitchState(el.swXhairOutline, cfg.crosshair_outline_enabled);

    const setXhairSlider = (slider, label, val, unit) => {
      if (slider && label && document.activeElement !== slider) {
        slider.value = String(val);
        label.textContent = `${val}${unit}`;
        setRangeFill(slider);
      }
    };
    setXhairSlider(el.setXhairLen, el.valXhairLen, Math.round(cfg.crosshair_length_px), ' px');
    setXhairSlider(el.setXhairThick, el.valXhairThick, Math.round(cfg.crosshair_thickness_px), ' px');
    setXhairSlider(el.setXhairGap, el.valXhairGap, Math.round(cfg.crosshair_gap_px), ' px');
    setXhairSlider(el.setXhairDotSize, el.valXhairDotSize, Math.round(cfg.crosshair_dot_size_px || 3), ' px');
    setXhairSlider(el.setXhairOutThick, el.valXhairOutThick, Math.round(cfg.crosshair_outline_thickness_px || 1), ' px');
    setXhairSlider(el.setXhairOpacity, el.valXhairOpacity, Math.round((cfg.crosshair_opacity || 0.95) * 100), '%');
    renderCrosshairPreview(cfg);
  }

  function renderSettingsTabContent(s, tab) {
    const cfg = s && s.settings;
    if (!cfg) return;

    if (tab === 'graphics') {
      if (el.setResolution.options.length === 0 && Array.isArray(cfg.resolution_presets) && cfg.resolution_presets.length > 0) {
        const frag = document.createDocumentFragment();
        cfg.resolution_presets.forEach((r) => {
          const opt = document.createElement('option');
          opt.value = `${r.width}x${r.height}`;
          opt.textContent = r.label;
          frag.appendChild(opt);
        });
        el.setResolution.replaceChildren(frag);
      }
      const resKey = `${cfg.resolution_width}x${cfg.resolution_height}`;
      if (lastKnownResKey !== resKey) {
        lastKnownResKey = resKey;
        let hasOption = false;
        const opts = el.setResolution.options;
        for (let i = 0; i < opts.length; i += 1) {
          if (opts[i].value === resKey) {
            hasOption = true;
            break;
          }
        }
        if (!hasOption) {
          const customOpt = document.createElement('option');
          customOpt.value = resKey;
          customOpt.textContent = `${cfg.resolution_width}x${cfg.resolution_height} (Custom)`;
          el.setResolution.appendChild(customOpt);
        }
      }
      el.setResolution.value = resKey;

      if (el.setFpsCap.options.length === 0 && Array.isArray(cfg.fps_caps) && cfg.fps_caps.length > 0) {
        const frag = document.createDocumentFragment();
        cfg.fps_caps.forEach((c) => {
          const opt = document.createElement('option');
          opt.value = c.id;
          opt.textContent = c.label;
          frag.appendChild(opt);
        });
        el.setFpsCap.replaceChildren(frag);
      }
      el.setFpsCap.value = cfg.fps_cap;

      setSwitchState(el.swFullscreen, cfg.fullscreen);
      setSwitchState(el.swVsync, cfg.vsync);

      const scalePresets = Array.isArray(cfg.ui_scale_presets) && cfg.ui_scale_presets.length > 0
        ? cfg.ui_scale_presets
        : [50, 100, 150, 200, 300, 400];
      const scaleKey = scalePresets.join(',');
      if (el.setUiScale && lastUiScaleKey !== scaleKey) {
        lastUiScaleKey = scaleKey;
        const frag = document.createDocumentFragment();
        scalePresets.forEach((pct) => {
          const opt = document.createElement('option');
          opt.value = String(pct);
          opt.textContent = formatUiScaleLabel(pct);
          frag.appendChild(opt);
        });
        el.setUiScale.replaceChildren(frag);
      }
      if (el.setUiScale) {
        el.setUiScale.value = String(cfg.ui_scale_percent || 100);
      }
      for (const btn of uiNodes.fpsModeBtns) {
        btn.classList.toggle('is-active', btn.getAttribute('data-mode') === cfg.fps_display);
      }

      setSwitchState(el.swFpsMinMax, cfg.fps_show_min_max_avg);
      setSwitchState(el.swFpsFrameMs, cfg.fps_show_frame_ms);
      setSwitchState(el.swFpsInputMs, cfg.fps_show_input_ms);
      setSwitchState(el.swFpsCpu, cfg.fps_show_cpu);
      setSwitchState(el.swFpsRam, cfg.fps_show_ram);
      setSwitchState(el.swFpsGpu, cfg.fps_show_gpu);
      return;
    }

    if (tab === 'performance') {
      renderParityBox(
        el.perfParityBox,
        el.perfParityBadge,
        el.perfParityList,
        el.btnPerfParityFixAll,
        el.btnPerfParityIgnoreAll,
        el.btnPerfParityReset,
        s.parity_check,
      );
      if (cfg.diagnostics) {
        renderDiagnostics(cfg.diagnostics);
      }
      const detectedCores = Math.max(1, cfg.perf_detected_cores || 1);
      const appliedThreads = Math.max(1, cfg.perf_applied_threads || detectedCores);
      const pendingThreads = cfg.perf_multithreading
        ? ((cfg.perf_worker_threads || 0) === 0 ? detectedCores : Math.min(detectedCores, cfg.perf_worker_threads))
        : 1;
      if (el.perfHwCores) el.perfHwCores.textContent = `${detectedCores} Cores`;
      if (el.perfHwThreads) {
        el.perfHwThreads.textContent = appliedThreads !== pendingThreads
          ? `${appliedThreads} \u2192 ${pendingThreads}`
          : `${appliedThreads}`;
      }
      if (el.perfHwGpu) el.perfHwGpu.textContent = cfg.perf_gpu_label || 'Detecting...';

      if (el.perfRestartBanner) {
        el.perfRestartBanner.classList.toggle('hidden', !cfg.perf_requires_restart);
        if (cfg.perf_requires_restart && el.perfRestartDesc) {
          const items = Array.isArray(cfg.perf_restart_reasons) && cfg.perf_restart_reasons.length > 0
            ? cfg.perf_restart_reasons.join(', ')
            : 'Hardware settings';
          el.perfRestartDesc.textContent = `Restart required to apply: ${items}. Pressing Restart App saves your settings and relaunches AimRituals.`;
        }
      }

      setSwitchState(el.swPerfBgCap, cfg.perf_background_fps_cap);
      setSwitchState(el.swPerfWebviewLow, cfg.perf_webview_low_memory);
      setSwitchState(el.swPerfTelemetry, cfg.perf_process_telemetry);
      setSwitchState(el.swPerfMt, cfg.perf_multithreading);

      const gpuOpts = Array.isArray(cfg.perf_gpu_options) && cfg.perf_gpu_options.length > 0
        ? cfg.perf_gpu_options
        : [
            { id: 'auto', label: 'Auto (Best Available)' },
            { id: 'integrated', label: 'Power Saving (Integrated)' },
            { id: 'discrete', label: 'High Performance (Dedicated)' },
          ];
      const gpuKey = gpuOpts.map((g) => `${g.id}\0${g.label}`).join('\n');
      if (el.setPerfGpu && lastPerfGpuKey !== gpuKey) {
        lastPerfGpuKey = gpuKey;
        const frag = document.createDocumentFragment();
        gpuOpts.forEach((g) => {
          const opt = document.createElement('option');
          opt.value = g.id;
          opt.textContent = g.label;
          frag.appendChild(opt);
        });
        el.setPerfGpu.replaceChildren(frag);
      }
      if (el.setPerfGpu) {
        el.setPerfGpu.value = cfg.perf_gpu_preference || 'auto';
      }

      const threadKey = `${detectedCores}|${cfg.perf_multithreading ? 1 : 0}`;
      if (lastPerfThreadsKey !== threadKey) {
        lastPerfThreadsKey = threadKey;
        const frag = document.createDocumentFragment();
        const autoOpt = document.createElement('option');
        autoOpt.value = '0';
        const autoThreads = Math.min(4, Math.max(1, detectedCores));
        autoOpt.textContent = `Auto (${autoThreads} of ${detectedCores} cores)`;
        frag.appendChild(autoOpt);
        const candidates = [1, 2, 4, 6, 8, 12, 16, detectedCores]
          .filter((n, idx, arr) => n >= 1 && n <= detectedCores && arr.indexOf(n) === idx)
          .sort((a, b) => a - b);
        for (const n of candidates) {
          const opt = document.createElement('option');
          opt.value = String(n);
          opt.textContent = `${n} Thread${n === 1 ? '' : 's'}`;
          frag.appendChild(opt);
        }
        el.setPerfThreads.replaceChildren(frag);
      }
      el.setPerfThreads.disabled = !cfg.perf_multithreading;
      el.setPerfThreads.value = cfg.perf_multithreading ? String(cfg.perf_worker_threads || 0) : '1';

      for (const btn of uiNodes.perfMsaaBtns) {
        btn.classList.toggle('is-active', btn.getAttribute('data-msaa') === cfg.perf_msaa);
      }
      for (const btn of uiNodes.perfMeshBtns) {
        btn.classList.toggle('is-active', btn.getAttribute('data-qual') === cfg.perf_target_mesh_quality);
      }
      for (const btn of uiNodes.perfLightingBtns) {
        btn.classList.toggle('is-active', btn.getAttribute('data-light') === cfg.perf_lighting_quality);
      }
      const renderScale = cfg.perf_render_scale_percent || 100;
      for (const btn of uiNodes.perfScaleBtns) {
        btn.classList.toggle('is-active', parseInt(btn.getAttribute('data-scale'), 10) === renderScale);
      }
      for (const btn of uiNodes.perfLatencyBtns) {
        btn.classList.toggle('is-active', parseInt(btn.getAttribute('data-lat'), 10) === (cfg.perf_max_frame_latency || 2));
      }
      const baseFlags = cfg.perf_background_fps_cap && !cfg.perf_webview_low_memory;
      const isPotato = baseFlags && !cfg.perf_process_telemetry
        && cfg.perf_msaa === 'off' && cfg.perf_target_mesh_quality === 'low' && cfg.perf_lighting_quality === 'very_low' && renderScale === 75;
      const isLow = baseFlags && !cfg.perf_process_telemetry
        && cfg.perf_msaa === 'off' && cfg.perf_target_mesh_quality === 'low' && cfg.perf_lighting_quality === 'low' && renderScale === 85;
      const isMedium = baseFlags && cfg.perf_process_telemetry
        && cfg.perf_msaa === '2x' && cfg.perf_target_mesh_quality === 'medium' && cfg.perf_lighting_quality === 'medium' && renderScale === 100;
      const isHigh = baseFlags && cfg.perf_process_telemetry
        && cfg.perf_msaa === '4x' && cfg.perf_target_mesh_quality === 'high' && cfg.perf_lighting_quality === 'medium' && renderScale === 100;
      const isUltra = baseFlags && cfg.perf_process_telemetry
        && cfg.perf_msaa === '8x' && cfg.perf_target_mesh_quality === 'high' && cfg.perf_lighting_quality === 'high' && renderScale === 100;
      el.btnPerfPresetPotato.classList.toggle('is-active', isPotato);
      el.btnPerfPresetLow.classList.toggle('is-active', isLow);
      el.btnPerfPresetMedium.classList.toggle('is-active', isMedium);
      el.btnPerfPresetHigh.classList.toggle('is-active', isHigh);
      el.btnPerfPresetUltra.classList.toggle('is-active', isUltra);
      return;
    }

    if (tab === 'audio') {
      setSwitchState(el.swAudioMuted, cfg.audio_muted);
      setSwitchState(el.swSpawnCue, cfg.audio_play_spawn_cue);
      if (el.swAudioUiSfx) setSwitchState(el.swAudioUiSfx, cfg.audio_play_ui_sfx);

      const setVol = (slider, label, val01) => {
        if (!slider || !label) return;
        const pct = Math.round((val01 || 0) * 100);
        if (document.activeElement !== slider) {
          slider.value = String(pct);
          label.textContent = `${pct}%`;
          setRangeFill(slider);
        }
      };
      setVol(el.setAudioMaster, el.valAudioMaster, cfg.audio_master);
      setVol(el.setAudioHit, el.valAudioHit, cfg.audio_hit);
      setVol(el.setAudioMiss, el.valAudioMiss, cfg.audio_miss);
      setVol(el.setAudioSpawn, el.valAudioSpawn, cfg.audio_spawn);
      setVol(el.setAudioUiSfx, el.valAudioUiSfx, cfg.audio_ui_sfx);
      return;
    }

    if (tab === 'hud') {
      setSwitchState(el.swCleanMode, cfg.hud_clean_mode);
      setSwitchState(el.swSessionPill, cfg.hud_show_session_pill);
      setSwitchState(el.swXhairVisible, cfg.hud_visible);
      setSwitchState(el.swVmVisible, cfg.viewmodel_visible);
      el.btnVmRight.classList.toggle('is-active', !cfg.viewmodel_left_handed);
      el.btnVmLeft.classList.toggle('is-active', cfg.viewmodel_left_handed);
      return;
    }

    if (tab === 'about') {
      if (el.aboutCreator) {
        el.aboutCreator.textContent = cfg.creator_credit || 'aaluMotaBhaalu';
      }
      el.aboutVersion.textContent = `v${cfg.app_version || '1.0.0'}`;
      if (el.aboutDataDir) {
        el.aboutDataDir.textContent = cfg.data_dir_label || 'Saved locally on this PC';
      }
      if (el.aboutCrashNotice) {
        if (s.crash_notice) {
          el.aboutCrashNotice.textContent = s.crash_notice;
          el.aboutCrashNotice.classList.add('is-error');
          el.aboutCrashNotice.classList.remove('hidden');
        } else {
          el.aboutCrashNotice.textContent = '';
          el.aboutCrashNotice.classList.add('hidden');
        }
      }
      if (el.aboutStatus) {
        if (s.status) {
          el.aboutStatus.textContent = s.status.text;
          el.aboutStatus.className = s.status.is_error ? 'status-text is-error' : 'status-text';
        } else {
          el.aboutStatus.textContent = '';
          el.aboutStatus.className = 'status-text';
        }
      }
    }
  }

  function renderSettings(s) {
    const cfg = s.settings;
    if (!cfg) return;

    if (pendingSettingsTab) {
      activeSettingsTab = pendingSettingsTab;
      pendingSettingsTab = null;
    }

    const activeTab = applySettingsTabUi(activeSettingsTab);
    renderSettingsTabContent(s, activeTab);

    const alerts = [];
    if (cfg.last_save_error) alerts.push(`Save error: ${cfg.last_save_error}`);
    if (Array.isArray(cfg.storage_warnings)) {
      cfg.storage_warnings.forEach((w) => alerts.push(w));
    }
    if (alerts.length > 0) {
      el.settingsAlert.textContent = alerts.join(' | ');
      el.settingsAlert.classList.toggle('is-error', !!cfg.last_save_error);
      el.settingsAlert.classList.remove('hidden');
    } else {
      el.settingsAlert.classList.add('hidden');
    }
  }

  function openProfileIoModal(mode, exportPayload, kind = 'profile') {
    ioModalMode = mode;
    ioEntityKind = kind;
    const noun = kind === 'crosshair'
      ? 'CROSSHAIR'
      : kind === 'routine'
        ? 'ROUTINE'
        : 'PROFILE';
    el.profileIoFeedback.textContent = '';
    el.profileIoFeedback.classList.remove('is-error');
    if (mode === 'export' && exportPayload) {
      el.profileIoKicker.textContent = `EXPORT ${noun}`;
      el.profileIoTitle.textContent = exportPayload.name || `EXPORTED ${noun}`;
      el.profileIoDesc.textContent = `Saved ${exportPayload.filename} to downloads. You can also copy the text below.`;
      el.profileIoTextarea.value = exportPayload.json;
      el.profileIoTextarea.readOnly = true;
      el.profileIoTextarea.scrollTop = 0;
      el.btnProfileIoBrowse.classList.add('hidden');
      el.btnProfileIoCopy.classList.remove('hidden');
      el.btnProfileIoSubmit.classList.add('hidden');
    } else {
      el.profileIoKicker.textContent = `IMPORT ${noun}`;
      el.profileIoTitle.textContent = `IMPORT ${noun}`;
      el.profileIoDesc.textContent = `Choose a saved file or paste exported ${noun.toLowerCase()} text below.`;
      el.profileIoTextarea.value = '';
      el.profileIoTextarea.readOnly = false;
      el.btnProfileIoBrowse.classList.remove('hidden');
      el.btnProfileIoCopy.classList.add('hidden');
      el.btnProfileIoSubmit.classList.remove('hidden');
      el.btnProfileIoSubmit.textContent = 'IMPORT';
    }
    el.profileIoModal.classList.remove('hidden');
  }

  function handleExportDownload(exp, kind) {
    lastExportSeq = exp.export_seq;
    openProfileIoModal('export', exp, kind);
    try {
      const blob = new Blob([exp.json], { type: 'application/json' });
      const url = URL.createObjectURL(blob);
      const a = document.createElement('a');
      a.href = url;
      a.download = exp.filename;
      document.body.appendChild(a);
      a.click();
      a.remove();
      setTimeout(() => URL.revokeObjectURL(url), 1000);
    } catch (_) {}
  }

  window.__aimritualsEnterTraining = () => {
    cancelCoalescedIpc();
    isWebviewHiddenInTraining = true;
    lastAckedRevealGen = 0;
    if (state) state.screen = 'training';
    draftLocal = null;
    routineDraft = null;
    routineDraftId = null;
    routineDirty = false;
    if (el.globalTopNav) el.globalTopNav.classList.add('hidden');
    el.screenMain.classList.add('hidden');
    el.screenProfiles.classList.add('hidden');
    el.screenSetup.classList.add('hidden');
    el.screenHistory.classList.add('hidden');
    el.screenSettings.classList.add('hidden');
    el.screenPause.classList.add('hidden');
    el.screenResults.classList.add('hidden');
    el.profileIoModal.classList.add('hidden');
    el.histTableBody.textContent = '';
    el.histPbStrip.textContent = '';
    el.resModeSubgrid.textContent = '';
    el.resDeltaRow.textContent = '';
    el.resRoutineSteps.textContent = '';
    lastHistoryRenderSig = '';
  };

  window.__aimritualsUpdate = (nextState) => {
    hydrateCatalogs(nextState);
    const revealingFromHidden = isWebviewHiddenInTraining;
    isWebviewHiddenInTraining = false;
    const prevScreen = state && state.screen;
    state = nextState;
    applyUiScale(state.settings && state.settings.ui_scale_percent);
    if (prevScreen && prevScreen !== state.screen && el.profileIoModal) {
      el.profileIoModal.classList.add('hidden');
    }

    if (state.exported_profile && state.exported_profile.export_seq !== lastExportSeq) {
      handleExportDownload(state.exported_profile, 'profile');
    } else if (state.exported_crosshair && state.exported_crosshair.export_seq !== lastExportSeq) {
      handleExportDownload(state.exported_crosshair, 'crosshair');
    } else if (state.exported_routine && state.exported_routine.export_seq !== lastExportSeq) {
      handleExportDownload(state.exported_routine, 'routine');
    }

    // Never show the upper navbar inside submenus (Settings, Loadout, Training, Progress).
    if (el.globalTopNav) {
      el.globalTopNav.classList.add('hidden');
    }
    const fromPause = Boolean(state.opened_from_pause);
    if (Array.isArray(uiNodes.submenuBackBtns)) {
      const label = fromPause ? '\u25C0 BACK TO PAUSE' : '\u25C0 BACK';
      for (const btn of uiNodes.submenuBackBtns) {
        btn.textContent = label;
        btn.classList.toggle('is-from-pause', fromPause);
      }
    }

    el.screenMain.classList.toggle('hidden', state.screen !== 'main_menu');
    el.screenProfiles.classList.toggle('hidden', state.screen !== 'profiles');
    el.screenSetup.classList.toggle('hidden', state.screen !== 'training_setup');
    el.screenHistory.classList.toggle('hidden', state.screen !== 'history');
    el.screenSettings.classList.toggle('hidden', state.screen !== 'settings');
    el.screenPause.classList.toggle('hidden', state.screen !== 'paused');
    el.screenResults.classList.toggle('hidden', state.screen !== 'results');

    if (state.screen === 'main_menu') {
      renderMainMenu(state);
    } else if (state.screen === 'profiles') {
      renderProfiles(state);
    } else if (state.screen === 'training_setup') {
      renderTrainingSetup(state);
    } else if (state.screen === 'history') {
      renderHistory(state);
    } else if (state.screen === 'settings') {
      renderSettings(state);
    } else if (state.screen === 'paused') {
      renderPause(state);
    } else if (state.screen === 'results') {
      renderResults(state);
    }

    const nextGen = Number(state.reveal_gen) || 0;
    if (state.screen && state.screen !== 'training' && (revealingFromHidden || (nextGen > 0 && nextGen !== lastAckedRevealGen))) {
      lastAckedRevealGen = nextGen;
      // Signal immediately after synchronous DOM update; hidden WebView2 controllers throttle timers/rAF.
      postIpc({ type: 'ui_frame_ready', gen: nextGen });
    }
  };

  function emitTrainingSetup(overrides) {
    if (!state) return;
    const ts = state.training_setup;
    const mode = overrides.mode ?? ts.mode;
    const difficulty = overrides.difficulty ?? ts.difficulty;
    const duration = overrides.duration_secs ?? ts.duration_secs;
    const sizeScale = overrides.target_size_scale ?? parseFloat(el.setupSizeSlider.value) ?? ts.target_size_scale;
    const botHeadScale = overrides.valorant_bot_head_scale ?? Boolean(ts.valorant_bot_head_scale);

    let customParams = 'custom_params' in overrides ? overrides.custom_params : null;
    if (customParams === null && difficulty === 'Custom' && overrides.mode === undefined) {
      const cp = { ...ts.custom_params };
      const spd = parseFloat(el.customSpeed.value);
      const ang = parseFloat(el.customAngle.value);
      const ttk = parseFloat(el.customTtk.value);
      const life = parseFloat(el.customLifetime.value);
      if (Number.isFinite(spd)) cp.target_speed = spd;
      if (Number.isFinite(ang)) cp.angular_range_deg = ang;
      if (Number.isFinite(ttk)) cp.hp_ttk_secs = ttk;
      if (Number.isFinite(life)) cp.target_lifetime_secs = life;
      customParams = cp;
    }

    postIpc({
      type: 'set_training_setup',
      mode,
      difficulty,
      duration_secs: duration,
      target_size_scale: sizeScale,
      valorant_bot_head_scale: botHeadScale,
      custom_params: customParams,
    });
  }

  function updateModeOption(patch) {
    if (!state) return;
    const nextCustom = {
      ...state.training_setup.custom_params,
      ...patch,
    };
    emitTrainingSetup({
      custom_params: nextCustom,
    });
    if (state.training_setup) {
      state.training_setup.custom_params = nextCustom;
      if (state.training_setup.effective_params) {
        Object.assign(state.training_setup.effective_params, patch);
      }
      renderTrainingSetup(state);
    }
  }
