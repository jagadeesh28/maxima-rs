/**
 * Operation Palette, Dynamic Parameter Forms, and Function Composer.
 */
import { fetchOperations, fetchFunctions } from './api.js';

let activeOp = 'simplify';
let operationsCatalog = [];
let detectedVariables = [];
let undoStack = [];
let userTouchedParams = new Set();

let onSubmitHandler = null;

export async function initPalette({
  opContainer,
  paramsContainer,
  composeSelect,
  composeWrapBtn,
  composeUndoBtn,
  composeClearBtn,
  inputEl,
  formatEl,
  onOpChanged,
  onParamsChanged,
  onSubmitShortcut
}) {
  onSubmitHandler = onSubmitShortcut || null;
  const paletteApi = {
    setDetectedVariables(vars) {
      detectedVariables = (vars || []).filter(v => !/^%(?:o\d+)?$/.test(v));
      const preserved = collectParams(paramsContainer);
      const merged = {};
      Object.entries(preserved).forEach(([k, v]) => {
        if (k === 'variable' || k === 'variables') {
          if (userTouchedParams.has(k)) merged[k] = v;
        } else {
          merged[k] = v;
        }
      });
      const preservedEnv = collectEnv(paramsContainer);
      renderParams(paramsContainer, activeOp, onParamsChanged, merged, preservedEnv);
    },
    getActiveOperation() {
      return activeOp;
    },
    getParams() {
      return collectParams(paramsContainer);
    },
    getEnv() {
      return collectEnv(paramsContainer);
    },
    setActiveOperation(opId, customParams = null) {
      activeOp = opId;
      userTouchedParams.clear();
      if (customParams) {
        Object.keys(customParams).forEach(k => userTouchedParams.add(k));
      }
      const btns = opContainer.querySelectorAll('.op-btn');
      btns.forEach(b => {
        const isActive = b.dataset.op === opId;
        b.classList.toggle('active', isActive);
        if (isActive) {
          // Auto-expand parent category accordion if collapsed
          const parentGroup = b.closest('.op-category-group');
          if (parentGroup && !parentGroup.classList.contains('open')) {
            parentGroup.classList.add('open');
            const hdr = parentGroup.querySelector('.op-category-header');
            if (hdr) hdr.setAttribute('aria-expanded', 'true');
          }
        }
      });
      renderParams(paramsContainer, activeOp, onParamsChanged, customParams);
      syncMatrixBuilderVisibility(activeOp);
      if (onOpChanged) onOpChanged(activeOp);
    }
  };

  try {
    const [opsData, funcsData] = await Promise.all([
      fetchOperations(),
      fetchFunctions()
    ]);
    operationsCatalog = Array.isArray(opsData) ? opsData : (opsData.operations || []);
    renderOperations(opContainer, operationsCatalog, (opId) => paletteApi.setActiveOperation(opId));
    const functionsList = Array.isArray(funcsData) ? funcsData : (funcsData.functions || []);
    renderComposer(composeSelect, functionsList);
    // Render initial active operation params
    paletteApi.setActiveOperation(activeOp);
  } catch (err) {
    console.error('Failed to initialize palette:', err);
  }

  // Composer button handlers
  if (composeWrapBtn) {
    composeWrapBtn.addEventListener('click', () => {
      wrapCurrentExpression(inputEl, formatEl, composeSelect.value, composeSelect);
    });
  }

  if (composeUndoBtn) {
    composeUndoBtn.addEventListener('click', () => {
      if (undoStack.length > 0) {
        inputEl.value = undoStack.pop();
        inputEl.dispatchEvent(new Event('input'));
      }
    });
  }

  if (composeClearBtn) {
    composeClearBtn.addEventListener('click', () => {
      if (inputEl.value) {
        undoStack.push(inputEl.value);
        inputEl.value = '';
        inputEl.dispatchEvent(new Event('input'));
      }
    });
  }

  initMathKeypad(inputEl, formatEl);
  initMatrixBuilder(inputEl, formatEl);

  return paletteApi;
}

function syncMatrixBuilderVisibility(opId) {
  const builder = document.getElementById('matrixBuilder');
  if (!builder) return;
  const op = operationsCatalog.find(o => o.id === opId);
  builder.style.display = (op && op.category === 'matrix') ? 'flex' : 'none';
}

function initMathKeypad(inputEl, formatEl) {
  const keypad = document.getElementById('mathKeypad');
  if (!keypad || !inputEl) return;
  keypad.querySelectorAll('.keypad-btn').forEach(btn => {
    btn.addEventListener('click', () => {
      const isLatex = formatEl && formatEl.value === 'latex';
      const snippet = isLatex ? (btn.dataset.latex || '') : (btn.dataset.maxima || '');
      if (!snippet) return;
      undoStack.push(inputEl.value);
      const start = inputEl.selectionStart ?? inputEl.value.length;
      const end = inputEl.selectionEnd ?? inputEl.value.length;
      const selected = inputEl.value.substring(start, end);
      let insertText = snippet;
      let cursorOffset = snippet.length;
      if (selected && snippet.includes('{}')) {
        insertText = snippet.replace('{}', selected);
        cursorOffset = insertText.length;
      } else if (selected && snippet.endsWith('()')) {
        insertText = snippet.slice(0, -1) + selected + ')';
        cursorOffset = insertText.length;
      } else if (snippet.endsWith('()')) {
        cursorOffset = snippet.length - 1;
      } else if (snippet.endsWith('{}')) {
        cursorOffset = snippet.length - 1;
      }
      inputEl.value = inputEl.value.substring(0, start) + insertText + inputEl.value.substring(end);
      inputEl.focus();
      inputEl.setSelectionRange(start + cursorOffset, start + cursorOffset);
      inputEl.dispatchEvent(new Event('input'));
    });
  });
}

function initMatrixBuilder(inputEl, formatEl) {
  const builder = document.getElementById('matrixBuilder');
  const grid = document.getElementById('matrixGrid');
  const insertBtn = document.getElementById('matrixInsertBtn');
  if (!builder || !grid || !insertBtn || !inputEl) return;

  let dim = 2;
  const renderGrid = () => {
    grid.innerHTML = '';
    grid.style.gridTemplateColumns = `repeat(${dim}, 1fr)`;
    for (let r = 0; r < dim; r++) {
      for (let c = 0; c < dim; c++) {
        const inp = document.createElement('input');
        inp.type = 'text';
        inp.className = 'matrix-cell-input';
        inp.value = r === c ? '1' : '0';
        inp.dataset.row = String(r);
        inp.dataset.col = String(c);
        inp.setAttribute('aria-label', `Row ${r + 1} Column ${c + 1}`);
        grid.appendChild(inp);
      }
    }
  };

  builder.querySelectorAll('.matrix-dim-btn').forEach(btn => {
    btn.addEventListener('click', () => {
      dim = parseInt(btn.dataset.dim || '2', 10);
      builder.querySelectorAll('.matrix-dim-btn').forEach(b => b.classList.toggle('active', b === btn));
      renderGrid();
    });
  });

  insertBtn.addEventListener('click', () => {
    const cells = Array.from(grid.querySelectorAll('.matrix-cell-input'));
    const rows = [];
    for (let r = 0; r < dim; r++) {
      const rowVals = [];
      for (let c = 0; c < dim; c++) {
        const cell = cells[r * dim + c];
        rowVals.push((cell && cell.value.trim()) ? cell.value.trim() : '0');
      }
      rows.push(`[${rowVals.join(', ')}]`);
    }
    undoStack.push(inputEl.value);
    if (formatEl) formatEl.value = 'maxima';
    inputEl.value = `matrix(${rows.join(', ')})`;
    inputEl.dispatchEvent(new Event('input'));
    inputEl.focus();
  });

  renderGrid();
}

const CATEGORY_META = {
  algebra: { name: 'Algebra', icon: '∑' },
  calculus: { name: 'Calculus', icon: '∫' },
  solve: { name: 'Solvers & ODEs', icon: '=' },
  matrix: { name: 'Matrix & Linear Algebra', icon: '[A]' },
  transform: { name: 'Transforms & BVPs', icon: 'ℒ' },
  assume: { name: 'Assumptions & Signs', icon: '≷' },
  complex: { name: 'Complex & Residues', icon: 'ℂ' },
  vector: { name: 'Vector & Multivariable', icon: '∇' },
  plot: { name: 'Plotting', icon: '∿' },
  codegen: { name: 'Code Generation', icon: 'rs' },
  reference: { name: 'Reference & Inspection', icon: '§' }
};

const CATEGORY_ORDER = [
  'algebra',
  'calculus',
  'solve',
  'matrix',
  'transform',
  'assume',
  'complex',
  'vector',
  'plot',
  'codegen',
  'reference'
];

function renderOperations(container, operations, onSelectOp) {
  container.innerHTML = '';

  // Group operations by category
  const groups = {};
  operations.forEach(op => {
    const cat = op.category || 'other';
    if (!groups[cat]) groups[cat] = [];
    groups[cat].push(op);
  });

  const allCats = [
    ...CATEGORY_ORDER.filter(c => groups[c]),
    ...Object.keys(groups).filter(c => !CATEGORY_ORDER.includes(c))
  ];

  allCats.forEach((cat, index) => {
    const ops = groups[cat];
    if (!ops || ops.length === 0) return;

    const meta = CATEGORY_META[cat] || { name: cat, icon: '▪' };
    const hasActiveOp = ops.some(op => op.id === activeOp);
    // Expand category containing activeOp, or default to the first (Algebra)
    const isOpen = hasActiveOp || (index === 0 && !allCats.some(c => (groups[c] || []).some(o => o.id === activeOp)));

    const groupDiv = document.createElement('div');
    groupDiv.className = `op-category-group ${isOpen ? 'open' : ''}`;
    groupDiv.dataset.cat = cat;

    // Accordion Dropdown Header
    const headerBtn = document.createElement('button');
    headerBtn.type = 'button';
    headerBtn.className = 'op-category-header';
    headerBtn.setAttribute('aria-expanded', isOpen ? 'true' : 'false');
    headerBtn.innerHTML = `
      <div class="cat-left">
        <span class="cat-icon">${meta.icon}</span>
        <span>${meta.name}</span>
        <span class="cat-badge">${ops.length}</span>
      </div>
      <svg class="cat-chevron" fill="none" stroke="currentColor" viewBox="0 0 24 24">
        <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M19 9l-7 7-7-7"></path>
      </svg>
    `;

    // Dropdown toggle click handler
    headerBtn.addEventListener('click', (e) => {
      e.preventDefault();
      const willOpen = !groupDiv.classList.contains('open');
      groupDiv.classList.toggle('open', willOpen);
      headerBtn.setAttribute('aria-expanded', willOpen ? 'true' : 'false');
    });

    // Accordion Dropdown Body
    const bodyDiv = document.createElement('div');
    bodyDiv.className = 'op-category-body';

    const gridDiv = document.createElement('div');
    gridDiv.className = 'op-grid';

    ops.forEach(op => {
      const btn = document.createElement('button');
      btn.type = 'button';
      btn.className = `op-btn math-btn ${op.id === activeOp ? 'active' : ''}`;
      btn.dataset.op = op.id;
      const fullLabel = op.name || op.label || op.id;
      const tip = op.description ? `${fullLabel} — ${op.description}` : fullLabel;
      btn.title = tip;
      btn.setAttribute('aria-label', tip);

      const notationSpan = document.createElement('span');
      notationSpan.className = 'math-notation';
      if (op.notation_latex && window.katex) {
        try {
          notationSpan.innerHTML = window.katex.renderToString(op.notation_latex, {
            displayMode: false,
            throwOnError: false
          });
        } catch (_) {
          notationSpan.textContent = fullLabel;
        }
      } else {
        notationSpan.textContent = fullLabel;
      }

      const subSpan = document.createElement('span');
      subSpan.className = 'math-sub';
      subSpan.textContent = op.short_code || op.id;

      btn.appendChild(notationSpan);
      btn.appendChild(subSpan);

      btn.addEventListener('click', (e) => {
        e.preventDefault();
        if (onSelectOp) onSelectOp(op.id);
      });
      gridDiv.appendChild(btn);
    });

    bodyDiv.appendChild(gridDiv);
    groupDiv.appendChild(headerBtn);
    groupDiv.appendChild(bodyDiv);
    container.appendChild(groupDiv);
  });
}

export function renderParams(container, opId, onParamsChanged, customParams = null, customEnv = null) {
  container.innerHTML = '';
  const op = operationsCatalog.find(o => o.id === opId);
  const paramsSection = document.getElementById('paramsSection');
  const activeOpBadge = document.getElementById('activeOpBadge');

  const hasParams = op && op.params && op.params.length > 0;
  const needsEnv = op && op.needs_env;

  if (!op || (!hasParams && !needsEnv)) {
    container.style.display = 'none';
    if (paramsSection) paramsSection.style.display = 'none';
    return;
  }

  if (activeOpBadge) {
    activeOpBadge.textContent = op.name || op.id;
  }
  if (paramsSection) {
    paramsSection.style.display = 'block';
  }

  container.style.display = 'flex';
  container.className = 'flex flex-wrap gap-3 p-3 bg-subtle rounded-lg border border-app mt-2';

  (op.params || []).forEach(param => {
    const field = document.createElement('div');
    field.className = 'flex-1 min-w-120 flex flex-col gap-1';

    const label = document.createElement('label');
    label.className = 'text-xs font-semibold text-muted uppercase';
    label.textContent = param.name === 'variable'
      ? 'Variable (w.r.t.)'
      : (param.name === 'lower'
        ? 'Lower Limit (a)'
        : (param.name === 'upper'
          ? 'Upper Limit (b)'
          : (param.name === 'center'
            ? 'Expansion Point (x0)'
            : (param.name === 'order'
              ? 'Series Order (N)'
              : param.name))));

    const defaultValue = (customParams && customParams[param.name] !== undefined && customParams[param.name] !== '')
      ? customParams[param.name]
      : ((param.default !== undefined && param.default !== null)
        ? param.default
        : param.default_value);

    const paramType = param.type || param.param_type;

    let input;
    if (paramType === 'enum' && Array.isArray(param.accepts) && param.accepts.length > 0) {
      input = document.createElement('select');
      input.name = param.name;
      param.accepts.forEach(optVal => {
        const opt = document.createElement('option');
        opt.value = optVal;
        opt.textContent = optVal;
        if (defaultValue === optVal) opt.selected = true;
        input.appendChild(opt);
      });
    } else if (param.name === 'variable') {
      input = document.createElement('input');
      input.type = 'text';
      input.name = param.name;
      const initialVal = (customParams && customParams.variable)
        || (detectedVariables.length > 0 ? detectedVariables[0] : (defaultValue || 'x'));
      input.value = initialVal;
      input.placeholder = 'e.g. x';
    } else if (param.name === 'variables') {
      input = document.createElement('input');
      input.type = 'text';
      input.name = param.name;
      const initialVal = (customParams && customParams.variables)
        || (detectedVariables.length > 0 ? detectedVariables.join(', ') : (defaultValue || 'x'));
      input.value = initialVal;
      input.placeholder = 'e.g. ' + (detectedVariables.length > 0 ? detectedVariables.join(', ') : 'x');
    } else {
      input = document.createElement('input');
      input.type = (paramType === 'integer' || paramType === 'int') ? 'number' : 'text';
      input.name = param.name;
      input.placeholder = param.description || param.name;
      if (defaultValue !== null && defaultValue !== undefined) {
        input.value = defaultValue;
      }
    }

    const inputId = `param-${param.name}`;
    label.htmlFor = inputId;
    input.id = inputId;
    input.dataset.param = param.name;
    input.className = 'text-xs py-1 px-2 bg-input border border-app rounded';
    input.addEventListener('input', () => {
      userTouchedParams.add(param.name);
      if (onParamsChanged) onParamsChanged();
    });
    input.addEventListener('change', () => {
      userTouchedParams.add(param.name);
      if (onParamsChanged) onParamsChanged();
    });
    input.addEventListener('keydown', (e) => {
      if (e.key === 'Enter' && (e.shiftKey || e.ctrlKey)) {
        e.preventDefault();
        if (onSubmitHandler) onSubmitHandler();
      }
    });

    field.appendChild(label);
    field.appendChild(input);
    container.appendChild(field);
  });

  if (needsEnv) {
    const envVars = detectedVariables.length > 0 ? detectedVariables : ['x'];
    envVars.forEach(v => {
      const field = document.createElement('div');
      field.className = 'flex-1 min-w-120 flex flex-col gap-1';

      const envId = `env-${v}`;
      const label = document.createElement('label');
      label.className = 'text-xs font-semibold text-muted uppercase';
      label.htmlFor = envId;
      label.textContent = `${v} =`;

      const input = document.createElement('input');
      input.type = 'text';
      input.id = envId;
      input.dataset.env = v;
      input.className = 'text-xs py-1 px-2 bg-input border border-app rounded';
      input.placeholder = 'e.g. 1.0';
      input.value = (customEnv && customEnv[v] !== undefined) ? customEnv[v] : '1';
      input.addEventListener('input', () => {
        if (onParamsChanged) onParamsChanged();
      });
      input.addEventListener('keydown', (e) => {
        if (e.key === 'Enter' && (e.shiftKey || e.ctrlKey)) {
          e.preventDefault();
          if (onSubmitHandler) onSubmitHandler();
        }
      });

      field.appendChild(label);
      field.appendChild(input);
      container.appendChild(field);
    });
  }
}

export function collectEnv(container) {
  const env = {};
  if (!container) return env;
  container.querySelectorAll('[data-env]').forEach(inp => {
    const key = inp.dataset.env;
    const val = inp.value.trim();
    if (key && val !== '') {
      env[key] = val;
    }
  });
  return env;
}

export function collectParams(container) {
  const params = {};
  if (!container) return params;
  const inputs = container.querySelectorAll('[data-param]');
  inputs.forEach(inp => {
    const name = inp.dataset.param;
    let val = inp.value.trim();
    if (inp.type === 'number') {
      const parsed = parseInt(val, 10);
      params[name] = isNaN(parsed) ? val : parsed;
    } else {
      params[name] = val;
    }
  });
  return params;
}

function renderComposer(select, functions) {
  select.innerHTML = '<option value="">-- Choose wrapper --</option>';
  const groups = {
    unary: document.createElement('optgroup'),
    binary: document.createElement('optgroup'),
    cas: document.createElement('optgroup')
  };
  groups.unary.label = 'Elementary Functions';
  groups.binary.label = 'Operators';
  groups.cas.label = 'CAS Transforms';

  functions.forEach(fn => {
    const opt = document.createElement('option');
    opt.value = fn.name;
    opt.textContent = fn.name;
    opt.dataset.kind = fn.kind;
    opt.dataset.maxima = fn.maxima_template;
    opt.dataset.latex = fn.latex_template;
    if (groups[fn.kind]) {
      groups[fn.kind].appendChild(opt);
    } else {
      select.appendChild(opt);
    }
  });

  if (groups.unary.children.length) select.appendChild(groups.unary);
  if (groups.cas.children.length) select.appendChild(groups.cas);
  if (groups.binary.children.length) select.appendChild(groups.binary);
}

function wrapCurrentExpression(inputEl, formatEl, fnName, selectEl) {
  if (!fnName) return;
  const current = inputEl.value;
  undoStack.push(current);

  const isLatex = formatEl.value === 'latex';
  const start = inputEl.selectionStart;
  const end = inputEl.selectionEnd;
  const selectedText = (start !== end) ? current.substring(start, end) : current;

  const chosenOpt = selectEl ? selectEl.querySelector(`option[value="${fnName}"]`) : null;
  const template = chosenOpt ? (isLatex ? chosenOpt.dataset.latex : chosenOpt.dataset.maxima) : null;

  let wrapped;
  if (template && template.includes('{}')) {
    let first = true;
    wrapped = template.replace(/\{\}/g, () => {
      if (first) {
        first = false;
        return selectedText || 'x';
      }
      return 'y';
    });
  } else if (isLatex) {
    wrapped = `\\${fnName}{${selectedText || 'x'}}`;
  } else {
    wrapped = `${fnName}(${selectedText || 'x'})`;
  }

  if (start !== end) {
    inputEl.value = current.substring(0, start) + wrapped + current.substring(end);
  } else {
    inputEl.value = wrapped;
  }

  inputEl.dispatchEvent(new Event('input'));
}
