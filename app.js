const savedLayout = (() => { try { return localStorage.getItem('elyvienne_projects_layout') === 'grid' ? 'grid' : 'table'; } catch { return 'table'; } })();
const savedLocalLayout = (() => { try { return localStorage.getItem('elyvienne_local_layout') === 'grid' ? 'grid' : 'table'; } catch { return 'table'; } })();
const state = {
  projects: [],
  localServices: [],
  activities: [],
  settings: {},
  user: null,
  view: 'projects',
  month: new Date(),
  editing: null,
  editingLocal: null,
  detailId: null,
  filter: 'all',
  layout: savedLayout,
  localFilter: 'all',
  localLayout: savedLocalLayout,
  checkingLocal: false,
};

const $ = (selector, root = document) => root.querySelector(selector);
const esc = value => String(value ?? '').replace(/[&<>"']/g, char => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[char]));
const statusClass = status => status === 'On' ? 's-active' : 's-completed';
const statusLabel = status => status === 'On' ? 'Active' : 'Inactive';

const ICONS = {
  globe: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3a14 14 0 0 1 0 18M12 3a14 14 0 0 0 0 18"/></svg>',
  code: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round"><polyline points="16 18 22 12 16 6"/><polyline points="8 6 2 12 8 18"/></svg>',
  spark: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3l1.9 5.8L20 11l-6.1 2.2L12 19l-1.9-5.8L4 11l6.1-2.2z"/></svg>',
  box: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round"><path d="M21 8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16z"/><path d="m3.3 7 8.7 5 8.7-5M12 22V12"/></svg>',
  layers: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round"><polygon points="12 2 2 7 12 12 22 7 12 2"/><polyline points="2 17 12 22 22 17"/><polyline points="2 12 12 17 22 12"/></svg>',
  calendar: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="4" width="18" height="17" rx="2"/><path d="M16 2v4M8 2v4M3 10h18"/></svg>',
  chevronRight: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m9 18 6-6-6-6"/></svg>',
  arrowLeft: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M19 12H5M12 19l-7-7 7-7"/></svg>',
  arrowRight: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12h14M12 5l7 7-7 7"/></svg>',
  dots: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><circle cx="12" cy="5" r="1"/><circle cx="12" cy="12" r="1"/><circle cx="12" cy="19" r="1"/></svg>',
  edit: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M11 4H4a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-7"/><path d="M18.5 2.5a2.121 2.121 0 0 1 3 3L12 15l-4 1 1-4z"/></svg>',
  eye: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M1 12s4-7 11-7 11 7 11 7-4 7-11 7-11-7-11-7z"/><circle cx="12" cy="12" r="3"/></svg>',
  power: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M18.36 6.64a9 9 0 1 1-12.73 0"/><line x1="12" y1="2" x2="12" y2="12"/></svg>',
  archive: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="2" y="3" width="20" height="5" rx="1"/><path d="M4 8v11a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8M10 12h4"/></svg>',
  trash: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><polyline points="3 6 5 6 21 6"/><path d="M19 6l-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6M10 11v6M14 11v6M9 6V4a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v2"/></svg>',
  copy: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="9" y="9" width="13" height="13" rx="2"/><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/></svg>',
  check: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><polyline points="20 6 9 17 4 12"/></svg>',
  plus: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"><path d="M12 5v14M5 12h14"/></svg>',
  clock: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9"/><polyline points="12 7 12 12 15 15"/></svg>',
  folder: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M4 6a2 2 0 0 1 2-2h4.5l2 2H18a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2z"/></svg>',
  server: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="4" width="18" height="6" rx="1.5"/><rect x="3" y="14" width="18" height="6" rx="1.5"/><circle cx="7" cy="7" r=".8" fill="currentColor"/><circle cx="7" cy="17" r=".8" fill="currentColor"/><path d="M11 7h6M11 17h6"/></svg>',
  terminal: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><polyline points="4 17 10 11 4 5"/><line x1="12" y1="19" x2="20" y2="19"/></svg>',
  database: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><ellipse cx="12" cy="5" rx="8" ry="3"/><path d="M4 5v14c0 1.66 3.58 3 8 3s8-1.34 8-3V5"/><path d="M4 12c0 1.66 3.58 3 8 3s8-1.34 8-3"/></svg>',
  externalLink: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M15 3h6v6"/><path d="M10 14 21 3"/><path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"/></svg>',
  refresh: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M21 12a9 9 0 1 1-2.64-6.36"/><polyline points="21 3 21 9 15 9"/></svg>',
};

const iconFor = name => {
  if (/website|landing|web/i.test(name)) return ICONS.globe;
  if (/app|api|mobile|system/i.test(name)) return ICONS.code;
  if (/brand|design|ui|ux/i.test(name)) return ICONS.spark;
  if (/packaging|print|box/i.test(name)) return ICONS.box;
  return ICONS.layers;
};

const localIconFor = service => {
  const name = service?.name || '';
  const proto = (service?.protocol || '').toLowerCase();
  if (/postgres|mysql|maria|redis|mongo|db|database|sql/i.test(name)) return ICONS.database;
  if (proto === 'ssh' || /ssh|terminal|shell|docker|k8s|kube/i.test(name)) return ICONS.terminal;
  if (/web|nginx|traefik|caddy|frontend|panel|grafana|dash/i.test(name)) return ICONS.globe;
  return ICONS.server;
};

const localToneFor = service => {
  const proto = (service?.protocol || 'http').toLowerCase();
  if (proto === 'https') return 't5';
  if (proto === 'ssh') return 't3';
  if (proto === 'tcp') return 't2';
  return service?.tone || 't1';
};

const formatHostPort = service => {
  const ip = service?.ip || '';
  const port = service?.port || '';
  if (!port) return ip;
  return ip.includes(':') ? `[${ip}]:${port}` : `${ip}:${port}`;
};

const formatEndpoint = service => {
  const base = formatHostPort(service);
  const proto = (service?.protocol || 'http').toLowerCase();
  const path = (proto === 'http' || proto === 'https') ? (service?.route_path || '') : '';
  return `${base}${path}`;
};

const serviceUrl = service => {
  const proto = (service?.protocol || 'http').toLowerCase();
  if (proto !== 'http' && proto !== 'https') return null;
  const endpoint = formatEndpoint(service);
  return endpoint ? `${proto}://${endpoint}` : null;
};

const checkSummary = service => {
  if (!service?.last_checked_at) return 'Belum dicek';
  const parts = [];
  if (service.last_check_info) parts.push(service.last_check_info);
  if (service.last_latency_ms !== null && service.last_latency_ms !== undefined) parts.push(`${service.last_latency_ms} ms`);
  return parts.join(' · ') || recentTime(service.last_checked_at);
};

const api = async (url, options = {}) => {
  const response = await fetch(url, { ...options, headers: { 'Content-Type': 'application/json', ...(options.headers || {}) } });
  if (!response.ok) {
    let message = `Request gagal (${response.status})`;
    try { const body = await response.text(); if (body) message = body; } catch {}
    throw new Error(message);
  }
  return response.status === 204 ? null : response.json();
};

let toastTimer = null;
const toast = (message, isError = false) => {
  const el = $('#toast');
  if (!el) return;
  el.textContent = message;
  el.classList.toggle('is-error', isError);
  el.classList.add('show');
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => el.classList.remove('show'), 2600);
};

const dateLabel = value => value ? new Intl.DateTimeFormat('id-ID', { day: 'numeric', month: 'short', year: 'numeric' }).format(new Date(`${value.slice(0, 10)}T12:00:00`)) : '—';
const formatTimestamp = value => value ? new Intl.DateTimeFormat('id-ID', { day: 'numeric', month: 'short', year: 'numeric' }).format(new Date(value)) : '—';
const recentTime = value => {
  const seconds = Math.max(0, (Date.now() - new Date(value).getTime()) / 1000);
  if (seconds < 60) return 'baru saja';
  if (seconds < 3600) return `${Math.floor(seconds / 60)} menit lalu`;
  if (seconds < 86400) return `${Math.floor(seconds / 3600)} jam lalu`;
  return `${Math.floor(seconds / 86400)} hari lalu`;
};
const dueMeta = value => {
  if (!value) return { text: '', cls: '' };
  const today = new Date();
  today.setHours(12, 0, 0, 0);
  const due = new Date(`${value.slice(0, 10)}T12:00:00`);
  const diff = Math.round((due - today) / 86400000);
  if (diff < 0) return { text: `Lewat ${Math.abs(diff)} hari`, cls: 'overdue' };
  if (diff === 0) return { text: 'Hari ini', cls: 'soon' };
  if (diff <= 7) return { text: `${diff} hari lagi`, cls: 'soon' };
  return { text: `${diff} hari lagi`, cls: '' };
};

const routePath = view => ({
  overview: '/overview',
  projects: '/projects',
  'local-development': '/local-development',
  calendar: '/calendar',
  settings: '/settings',
  profile: '/profile',
}[view] || '/projects');
const crumbSep = () => `<span class="crumb-sep">${ICONS.chevronRight}</span>`;
const visibleProjects = () => state.projects.filter(project => !project.archived);
const isDueThisMonth = project => {
  if (!project.due) return false;
  const date = new Date(`${project.due.slice(0, 10)}T12:00:00`), now = new Date();
  return date.getMonth() === now.getMonth() && date.getFullYear() === now.getFullYear();
};

function setCrumb(parts) {
  const crumb = $('.crumb');
  if (!crumb) return;
  crumb.innerHTML = parts.join(crumbSep());
}

function routeFromLocation() {
  const path = location.pathname.replace(/\/+$/, '') || '/';
  const detail = path.match(/^\/projects\/([0-9a-f-]{36})$/i);
  if (detail) return { view: 'detail', id: detail[1] };
  if (path === '/login') return { view: 'login' };
  if (path === '/register') return { view: 'register' };
  if (path === '/overview') return { view: 'overview' };
  if (path === '/local-development') return { view: 'local-development' };
  if (path === '/calendar') return { view: 'calendar' };
  if (path === '/settings') return { view: 'settings' };
  if (path === '/profile') return { view: 'profile' };
  return { view: 'projects' };
}

function renderAuth(mode) {
  const register = mode === 'register', view = $('#authView');
  document.title = `${register ? 'Daftar' : 'Masuk'} — Elyvienne`;
  view.hidden = false;
  $('.app').hidden = true;
  $('#authForm')?.addEventListener('submit', async event => {
    event.preventDefault();
    const form = new FormData(event.currentTarget), body = Object.fromEntries(form);
    const errorEl = $('#authError');
    errorEl.classList.remove('show');
    try {
      await api(`/api/auth/${register ? 'register' : 'login'}`, { method: 'POST', body: JSON.stringify(body) });
      location.assign('/overview');
    } catch (error) {
      errorEl.textContent = error.message;
      errorEl.classList.add('show');
    }
  });
}

async function boot() {
  const route = routeFromLocation();
  if (route.view === 'login' || route.view === 'register') {
    try { await api('/api/auth/me'); location.replace('/overview'); return; } catch {}
    renderAuth(route.view);
    return;
  }
  try { state.user = await api('/api/auth/me'); } catch { location.replace('/login'); return; }
  $('#authView').hidden = true;
  $('.app').hidden = false;
  const initials = state.user.name.trim().split(/\s+/).map(part => part[0]).join('').slice(0, 2).toUpperCase();
  const userStrong = $('.user strong'), userAvatar = $('.user .avatar'), topAvatar = $('#topAvatar'), userEmail = $('#workspaceAdminEmail');
  if (userStrong) userStrong.textContent = state.user.name;
  if (userEmail) userEmail.textContent = state.user.email;
  if (userAvatar) userAvatar.textContent = initials;
  if (topAvatar) topAvatar.textContent = initials;
  state.view = route.view;
  state.detailId = route.id || null;
  try { await refresh(); } catch (error) { toast(`Gagal memuat data: ${error.message}`, true); }
  if (state.view === 'local-development') {
    if (state.localServices.length) checkAllLocalServices({ silent: true });
    setInterval(() => {
      const modalOpen = $('#localModalBackdrop')?.classList.contains('show');
      if (document.visibilityState === 'visible' && !state.checkingLocal && !modalOpen && state.localServices.length) {
        checkAllLocalServices({ silent: true });
      }
    }, 30000);
  }
}

async function refresh() {
  const [projects, localServices, activities, settings] = await Promise.all([
    api('/api/projects'),
    api('/api/local-services'),
    api('/api/activities'),
    api('/api/settings'),
  ]);
  state.projects = projects;
  state.localServices = localServices;
  state.activities = activities;
  state.settings = settings;
  renderStats();
  renderProjects();
  renderLower();
  if (state.detailId) {
    state.view = 'detail';
    renderProjectDetail(state.detailId);
  } else if (state.view !== 'projects') {
    renderPage(state.view);
  }
}

function renderStats() {
  const activeList = visibleProjects();
  const on = activeList.filter(project => project.status === 'On').length;
  const off = activeList.length - on;
  const due = activeList.filter(isDueThisMonth).length;
  [['totalStat', activeList.length], ['activeStat', on], ['reviewStat', off], ['completeStat', due]].forEach(([id, value]) => {
    const el = $(`#${id}`);
    if (el) el.textContent = String(value).padStart(2, '0');
  });
  const countAll = $('#countAll'), countOn = $('#countOn'), countOff = $('#countOff');
  if (countAll) countAll.textContent = activeList.length;
  if (countOn) countOn.textContent = on;
  if (countOff) countOff.textContent = off;

  const countEl = $('#sidebarActiveCount'), barEl = $('#sidebarProgress');
  if (countEl) countEl.textContent = on;
  if (barEl) barEl.style.width = `${Math.min(100, (on / 7) * 100)}%`;

  const wsName = $('#workspaceName'), wsEmail = $('#workspaceAdminEmail');
  if (wsName) wsName.textContent = state.settings.workspace || 'Workspace';
  if (wsEmail) wsEmail.textContent = state.user?.email || 'Admin workspace';
}

function rowMenuMarkup(project, prefix) {
  return `
    <div class="row-actions">
      <button type="button" class="dots" aria-label="Aksi project" data-menu="${prefix}-${esc(project.id)}">${ICONS.dots}</button>
      <div class="row-menu" id="menu-${prefix}-${esc(project.id)}">
        <button type="button" data-open-project="${esc(project.id)}">${ICONS.eye}<span>Lihat detail</span></button>
        <button type="button" data-edit="${esc(project.id)}">${ICONS.edit}<span>Edit project</span></button>
        <button type="button" data-toggle-row="${esc(project.id)}">${ICONS.power}<span>${project.status === 'On' ? 'Nonaktifkan' : 'Aktifkan'}</span></button>
        <div class="menu-sep"></div>
        <button type="button" class="delete" data-delete="${esc(project.id)}">${ICONS.trash}<span>Hapus project</span></button>
      </div>
    </div>`;
}

function renderProjects() {
  const projectRows = $('#projectRows');
  const cardsGrid = $('#projectCardsGrid');
  const tableWrap = $('#projectsTableWrap');
  if (!projectRows || !cardsGrid || !tableWrap) return;

  const activeList = visibleProjects();
  const query = ($('#search')?.value || '').trim().toLowerCase();
  const filter = state.filter || 'all';
  const rows = activeList.filter(project =>
    (!query || `${project.name} ${project.client} ${project.id}`.toLowerCase().includes(query)) &&
    (filter === 'all' || filter === project.status)
  );

  // Sync filter tabs & layout toggle UI
  document.querySelectorAll('[data-filter]').forEach(btn => {
    const active = btn.dataset.filter === filter;
    btn.classList.toggle('active', active);
    btn.setAttribute('aria-selected', String(active));
  });
  document.querySelectorAll('[data-layout]').forEach(btn => {
    btn.classList.toggle('active', btn.dataset.layout === state.layout);
  });

  const isGrid = state.layout === 'grid';
  tableWrap.hidden = isGrid;
  cardsGrid.hidden = !isGrid;

  const emptyTitle = query || filter !== 'all' ? 'Project tidak ditemukan' : 'Belum ada project';
  const emptyDesc = query || filter !== 'all'
    ? 'Coba ubah kata kunci pencarian atau pilih tab status lain.'
    : 'Klik "Tambah project" untuk mulai mengelola workspace kamu.';

  // Table rows
  projectRows.innerHTML = rows.length
    ? rows.map(project => {
        const meta = dueMeta(project.due);
        return `
          <tr>
            <td>
              <button type="button" class="project-link" data-open-project="${esc(project.id)}">
                <div class="project-thumb ${esc(project.tone)}">${iconFor(project.name)}</div>
                <div class="project-link-meta">
                  <strong>${esc(project.name)}</strong>
                  <small><span>${esc(project.category || 'Design & Development')}</span><span class="id-chip">${esc(project.id.slice(0, 8))}</span></small>
                </div>
              </button>
            </td>
            <td class="client">${esc(project.client)}</td>
            <td><span class="status ${statusClass(project.status)}">${esc(statusLabel(project.status))}</span></td>
            <td>
              <div class="due-wrap">
                <span class="due">${esc(dateLabel(project.due))}</span>
                ${meta.text ? `<span class="due-hint ${meta.cls}">${esc(meta.text)}</span>` : ''}
              </div>
            </td>
            <td>${rowMenuMarkup(project, 'tbl')}</td>
          </tr>`;
      }).join('')
    : `<tr><td colspan="5"><div class="empty"><div class="empty-icon">${ICONS.folder}</div><b>${emptyTitle}</b>${emptyDesc}</div></td></tr>`;

  // Grid cards
  cardsGrid.innerHTML = rows.length
    ? rows.map(project => {
        const meta = dueMeta(project.due);
        return `
          <article class="project-card">
            <div class="project-card-top">
              <div class="project-thumb ${esc(project.tone)}">${iconFor(project.name)}</div>
              <div class="project-card-top-right">
                <span class="status ${statusClass(project.status)}">${esc(statusLabel(project.status))}</span>
                ${rowMenuMarkup(project, 'crd')}
              </div>
            </div>
            <button type="button" class="project-card-body" data-open-project="${esc(project.id)}">
              <h3>${esc(project.name)}</h3>
              <span class="project-card-client">${esc(project.client)} · ${esc(project.category || 'Design & Development')}</span>
              <p class="project-card-desc">${project.description ? esc(project.description) : 'Belum ada catatan ringkas untuk project ini.'}</p>
            </button>
            <div class="project-card-id">
              <code title="${esc(project.id)}">${esc(project.id)}</code>
              <button type="button" class="copy-app-id" data-copy-app-id="${esc(project.id)}" aria-label="Salin APP ID" title="Salin APP ID">${ICONS.copy}</button>
            </div>
            <div class="project-card-foot">
              <div class="due-wrap">
                <span class="due">${esc(dateLabel(project.due))}</span>
                ${meta.text ? `<span class="due-hint ${meta.cls}">${esc(meta.text)}</span>` : ''}
              </div>
              <button type="button" class="card-open-link" data-open-project="${esc(project.id)}"><span>Detail</span>${ICONS.arrowRight}</button>
            </div>
          </article>`;
      }).join('')
    : `<div class="project-cards-empty"><div class="empty"><div class="empty-icon">${ICONS.folder}</div><b>${emptyTitle}</b>${emptyDesc}</div></div>`;

  const resultCount = $('#resultCount');
  if (resultCount) resultCount.textContent = `Menampilkan ${rows.length} dari ${activeList.length} project`;
}

function activityDotMeta(action) {
  if (/hapus/i.test(action)) return { cls: 'amber', icon: ICONS.trash };
  if (/tambah/i.test(action)) return { cls: '', icon: ICONS.plus };
  if (/perbarui|edit/i.test(action)) return { cls: 'indigo', icon: ICONS.edit };
  if (/arsip/i.test(action)) return { cls: 'amber', icon: ICONS.archive };
  return { cls: '', icon: ICONS.check };
}

function renderActivity(items) {
  if (!items.length) {
    return `<div class="empty" style="padding:26px 8px"><div class="empty-icon">${ICONS.clock}</div><b>Belum ada aktivitas</b>Perubahan project akan tercatat di sini.</div>`;
  }
  return items.map(item => {
    const meta = activityDotMeta(item.action);
    return `
      <div class="activity">
        <div class="act-dot ${meta.cls}">${meta.icon}</div>
        <div class="act-copy">
          <b>${esc(item.actor)}</b> ${esc(item.action)} <b>${esc(item.target)}</b>
          <small>${esc(recentTime(item.created_at))}</small>
        </div>
      </div>`;
  }).join('');
}

function renderLower() {
  const lower = $('.lower');
  if (!lower) return;
  const activeList = visibleProjects();
  const total = activeList.length;
  const on = activeList.filter(project => project.status === 'On').length;
  const off = total - on;
  const onPct = total ? Math.round((on / total) * 100) : 0;
  const offPct = total ? 100 - onPct : 0;

  lower.innerHTML = `
    <div class="lower-card">
      <div class="lower-title">
        <h3>Aktivitas terbaru</h3>
        <button type="button" data-goto="overview">Lihat semua →</button>
      </div>
      <div class="activity-list">${renderActivity(state.activities.slice(0, 4))}</div>
    </div>
    <div class="lower-card">
      <div class="lower-title">
        <h3>Distribusi status</h3>
      </div>
      <div class="status-bar-stacked" aria-label="Distribusi status project">
        <div class="seg-on" style="width:${onPct}%"></div>
        <div class="seg-off" style="width:${offPct}%"></div>
      </div>
      <div class="legend-list">
        <div class="legend-item">
          <span class="legend-label"><i class="legend-dot"></i>Active (On)</span>
          <b>${on} project (${onPct}%)</b>
        </div>
        <div class="legend-item">
          <span class="legend-label"><i class="legend-dot off"></i>Inactive (Off)</span>
          <b>${off} project (${offPct}%)</b>
        </div>
      </div>
    </div>`;
}

function pageHead(kicker, title, description, actionHtml = '') {
  return `<section class="page-head"><div><div class="eyebrow">${esc(kicker)}</div><h1>${esc(title)}</h1><p>${esc(description)}</p></div>${actionHtml ? `<div class="head-actions">${actionHtml}</div>` : ''}</section>`;
}

function renderOverview() {
  const activeList = visibleProjects();
  const total = activeList.length;
  const on = activeList.filter(project => project.status === 'On').length;
  const off = total - on;
  const due = activeList.filter(isDueThisMonth).length;
  const onPct = total ? Math.round((on / total) * 100) : 0;
  const offPct = total ? 100 - onPct : 0;
  const firstName = state.user?.name ? `, ${state.user.name.split(/\s+/)[0]}` : '';

  $('#overviewHeading').innerHTML = pageHead(
    'Overview',
    `Selamat datang${firstName}`,
    'Ringkasan kondisi project, tenggat waktu, dan aktivitas terbaru workspace.',
    `<button class="primary" id="addBtn" type="button">${ICONS.plus}<span>Tambah project</span></button>`
  );

  $('#overviewStats').innerHTML = `
    <div class="metric-cell">
      <div class="metric-label"><span>Total project</span><span class="metric-dot"></span></div>
      <div class="metric-value">${String(total).padStart(2, '0')}</div>
      <div class="metric-sub">Tidak termasuk arsip</div>
    </div>
    <div class="metric-cell">
      <div class="metric-label"><span>Active (On)</span><span class="metric-dot on"></span></div>
      <div class="metric-value">${String(on).padStart(2, '0')}</div>
      <div class="metric-sub">${onPct}% dari total project</div>
    </div>
    <div class="metric-cell">
      <div class="metric-label"><span>Inactive (Off)</span><span class="metric-dot amber"></span></div>
      <div class="metric-value">${String(off).padStart(2, '0')}</div>
      <div class="metric-sub">${offPct}% dari total project</div>
    </div>
    <div class="metric-cell">
      <div class="metric-label"><span>Deadline bulan ini</span><span class="metric-dot indigo"></span></div>
      <div class="metric-value">${String(due).padStart(2, '0')}</div>
      <div class="metric-sub">Jatuh tempo bulan ini</div>
    </div>`;

  $('#overviewProjects').innerHTML = activeList.slice(0, 5).map(project => `
    <button type="button" class="project-row project-row-button" data-open-project="${esc(project.id)}">
      <div class="project-thumb ${esc(project.tone)}">${iconFor(project.name)}</div>
      <div class="project-info">
        <strong>${esc(project.name)}</strong>
        <small>${esc(project.client)} · ${esc(dateLabel(project.due))}</small>
      </div>
      <div class="row-meta-right">
        <span class="status ${statusClass(project.status)}">${esc(statusLabel(project.status))}</span>
        <span class="row-chevron">${ICONS.chevronRight}</span>
      </div>
    </button>`).join('') || `<div class="empty"><div class="empty-icon">${ICONS.folder}</div><b>Belum ada project</b>Tambahkan project baru untuk memulai.</div>`;

  $('#overviewActivity').innerHTML = renderActivity(state.activities.slice(0, 5));
  $('#overviewOnSummary').textContent = `${on} dari ${total} project saat ini berstatus Active (${onPct}%).`;
  $('#overviewOffSummary').textContent = `${off} project berstatus Inactive. Project baru secara default dibuat dengan status Off (Inactive).`;
  const segOn = $('#overviewSegOn'), segOff = $('#overviewSegOff');
  if (segOn) segOn.style.width = `${onPct}%`;
  if (segOff) segOff.style.width = `${offPct}%`;

  const upcomingEl = $('#overviewUpcoming');
  if (upcomingEl) {
    const upcoming = [...activeList]
      .filter(project => project.due)
      .sort((a, b) => a.due.localeCompare(b.due))
      .slice(0, 4);
    upcomingEl.innerHTML = upcoming.length
      ? upcoming.map(project => {
          const meta = dueMeta(project.due);
          return `
            <button type="button" class="project-row project-row-button" data-open-project="${esc(project.id)}">
              <div class="project-info">
                <strong>${esc(project.name)}</strong>
                <small>${esc(dateLabel(project.due))}${meta.text ? ` · <span class="due-hint ${meta.cls}">${esc(meta.text)}</span>` : ''}</small>
              </div>
              <span class="row-chevron">${ICONS.chevronRight}</span>
            </button>`;
        }).join('')
      : '<div class="empty" style="padding:20px 8px">Belum ada tenggat waktu.</div>';
  }
}

function renderCalendar() {
  const names = ['Januari', 'Februari', 'Maret', 'April', 'Mei', 'Juni', 'Juli', 'Agustus', 'September', 'Oktober', 'November', 'Desember'];
  const year = state.month.getFullYear(), month = state.month.getMonth();
  const first = new Date(year, month, 1), offset = (first.getDay() + 6) % 7;
  const days = new Date(year, month + 1, 0).getDate();
  const activeList = visibleProjects();

  $('#calendarHeading').innerHTML = pageHead('Schedule', 'Calendar', 'Pantau jadwal deadline seluruh project dalam tampilan bulanan.');
  $('#calendarMonth').textContent = `${names[month]} ${year}`;

  let cells = ['Sen', 'Sel', 'Rab', 'Kam', 'Jum', 'Sab', 'Min'].map(day => `<div class="calendar-dayname">${day}</div>`).join('');
  for (let i = 0; i < offset; i++) cells += '<div class="calendar-cell is-muted"></div>';
  const today = new Date();
  for (let day = 1; day <= days; day++) {
    const colIndex = (offset + day - 1) % 7;
    const isWeekend = colIndex >= 5;
    const isToday = day === today.getDate() && month === today.getMonth() && year === today.getFullYear();
    const events = activeList.filter(project => {
      if (!project.due) return false;
      const date = new Date(`${project.due.slice(0, 10)}T12:00:00`);
      return date.getDate() === day && date.getMonth() === month && date.getFullYear() === year;
    });
    cells += `<div class="calendar-cell ${isWeekend ? 'is-weekend' : ''}"><span class="calendar-date ${isToday ? 'today' : ''}">${day}</span>${events.map(project => `<button type="button" class="cal-event ${project.status === 'Off' ? 'planning' : ''}" data-open-project="${esc(project.id)}" title="${esc(project.name)} (${esc(statusLabel(project.status))})">${esc(project.name)}</button>`).join('')}</div>`;
  }
  const trailing = (7 - ((offset + days) % 7)) % 7;
  for (let i = 0; i < trailing; i++) cells += '<div class="calendar-cell is-muted"></div>';
  $('#calendarGrid').innerHTML = cells;
}

function renderSettingsTab(tabKey) {
  document.querySelectorAll('[data-settings-tab]').forEach(item => item.classList.toggle('selected', item.dataset.settingsTab === tabKey));
  const settings = state.settings;
  if (tabKey === 'general') {
    $('#settingsPanel').innerHTML = `
      <form class="settings-form" id="settingsForm">
        <div class="field">
          <label for="wsWorkspace">Nama workspace</label>
          <input id="wsWorkspace" name="workspace" value="${esc(settings.workspace)}" required />
        </div>
        <div class="field">
          <label for="wsEmail">Alamat email admin</label>
          <input id="wsEmail" name="email" type="email" value="${esc(settings.email)}" required />
        </div>
        <div class="field">
          <label for="wsTimezone">Zona waktu</label>
          <select id="wsTimezone" name="timezone">${['Asia/Jakarta (WIB)', 'Asia/Makassar (WITA)', 'Asia/Jayapura (WIT)'].map(zone => `<option ${settings.timezone === zone ? 'selected' : ''}>${zone}</option>`).join('')}</select>
        </div>
        <button class="primary settings-save" type="submit">Simpan perubahan</button>
      </form>`;
    return;
  }
  if (tabKey === 'notifications') {
    $('#settingsPanel').innerHTML = [
      ['notifications_project', 'Update project', 'Terima notifikasi saat status atau deadline project berubah.'],
      ['notifications_weekly', 'Ringkasan mingguan', 'Kirim rangkuman aktivitas project setiap Senin pagi.'],
    ].map(([key, label, description]) => `
      <div class="setting-line">
        <div><strong>${label}</strong><small>${description}</small></div>
        <button type="button" class="toggle ${settings[key] ? 'on' : ''}" data-setting="${key}" aria-label="${label}" aria-pressed="${Boolean(settings[key])}"></button>
      </div>`).join('');
    return;
  }
  const slug = String(settings.workspace || '').toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '');
  $('#settingsPanel').innerHTML = `
    <div class="settings-form">
      <div class="field">
        <label for="wsSlug">Slug workspace</label>
        <input id="wsSlug" value="${esc(slug)}" readonly />
      </div>
      <div class="setting-line">
        <div><strong>Workspace publik</strong><small>Workspace dapat dilihat melalui tautan berbagi.</small></div>
        <button type="button" class="toggle ${settings.workspace_public ? 'on' : ''}" data-setting="workspace_public" aria-label="Workspace publik" aria-pressed="${Boolean(settings.workspace_public)}"></button>
      </div>
    </div>`;
}

function renderSettings() {
  $('#settingsHeading').innerHTML = pageHead('Preferences', 'Settings', 'Atur identitas workspace, zona waktu, dan preferensi notifikasi.');
  renderSettingsTab('general');
}

function renderProfile() {
  const settings = state.settings, name = state.user?.name || 'Administrator';
  $('#profileHeading').innerHTML = pageHead('Account', 'Profile', 'Informasi akun administrator dan detail workspace aktif.');
  $('#profileAvatar').textContent = name.split(/\s+/).map(part => part[0]).join('').slice(0, 2).toUpperCase();
  $('#profileName').textContent = name;
  $('#profileEmail').textContent = state.user?.email || '—';
  $('#profileWorkspace').textContent = settings.workspace || '—';
  $('#profileTimezone').textContent = settings.timezone || '—';
}

function localRowMenuMarkup(service, prefix) {
  const url = serviceUrl(service);
  const endpoint = formatEndpoint(service);
  return `
    <div class="row-actions">
      <button type="button" class="dots" aria-label="Aksi layanan lokal" data-local-menu="${prefix}-${esc(service.id)}">${ICONS.dots}</button>
      <div class="row-menu" id="menu-${prefix}-${esc(service.id)}">
        <button type="button" data-local-check="${esc(service.id)}">${ICONS.refresh}<span>Cek ulang</span></button>
        ${url ? `<a class="row-menu-link" href="${esc(url)}" target="_blank" rel="noopener noreferrer">${ICONS.externalLink}<span>Buka di tab baru</span></a>` : ''}
        <button type="button" data-copy-text="${esc(endpoint)}" data-copy-label="Endpoint">${ICONS.copy}<span>Salin ${service.port || service.route_path ? 'endpoint' : 'IP'}</span></button>
        <button type="button" data-local-edit="${esc(service.id)}">${ICONS.edit}<span>Edit</span></button>
        <div class="menu-sep"></div>
        <button type="button" class="delete" data-local-delete="${esc(service.id)}">${ICONS.trash}<span>Hapus</span></button>
      </div>
    </div>`;
}

async function checkAllLocalServices({ silent = false } = {}) {
  if (state.checkingLocal) return;
  state.checkingLocal = true;
  const btn = $('#localCheckAllBtn');
  if (btn) {
    btn.disabled = true;
    btn.classList.add('is-spinning');
    const span = btn.querySelector('span');
    if (span) span.textContent = 'Mengecek...';
  }
  try {
    const checked = await api('/api/local-services/check', { method: 'POST' });
    state.localServices = checked;
    renderLocalServices();
    if (!silent) {
      const on = checked.filter(item => item.status === 'On').length;
      const off = checked.length - on;
      toast(`Cek selesai: ${on} Active, ${off} Inactive`);
    }
  } catch (error) {
    if (!silent) toast(`Gagal mengecek status: ${error.message}`, true);
  } finally {
    state.checkingLocal = false;
    if (btn) {
      btn.disabled = false;
      btn.classList.remove('is-spinning');
      const span = btn.querySelector('span');
      if (span) span.textContent = 'Cek status';
    }
  }
}

function renderLocalStats() {
  const list = state.localServices;
  const on = list.filter(item => item.status === 'On').length;
  const off = list.length - on;
  const uniqueIps = new Set(list.map(item => item.ip.trim().toLowerCase()).filter(Boolean)).size;
  [['localTotalStat', list.length], ['localActiveStat', on], ['localInactiveStat', off], ['localUniqueIpStat', uniqueIps]].forEach(([id, value]) => {
    const el = $(`#${id}`);
    if (el) el.textContent = String(value).padStart(2, '0');
  });
  const countAll = $('#localCountAll'), countOn = $('#localCountOn'), countOff = $('#localCountOff');
  if (countAll) countAll.textContent = list.length;
  if (countOn) countOn.textContent = on;
  if (countOff) countOff.textContent = off;
}

function renderLocalLower() {
  const lower = $('#localLower');
  if (!lower) return;
  const list = state.localServices;
  const total = list.length;
  const on = list.filter(item => item.status === 'On').length;
  const off = total - on;
  const onPct = total ? Math.round((on / total) * 100) : 0;
  const offPct = total ? 100 - onPct : 0;
  const localActivities = state.activities.filter(item => /local service/i.test(item.action)).slice(0, 4);

  lower.innerHTML = `
    <div class="lower-card">
      <div class="lower-title">
        <h3>Aktivitas local development</h3>
        <button type="button" data-goto="overview">Lihat semua →</button>
      </div>
      <div class="activity-list">${localActivities.length ? renderActivity(localActivities) : `<div class="empty" style="padding:26px 8px"><div class="empty-icon">${ICONS.clock}</div><b>Belum ada aktivitas</b>Perubahan IP dan port akan tercatat di sini.</div>`}</div>
    </div>
    <div class="lower-card">
      <div class="lower-title">
        <h3>Distribusi status</h3>
      </div>
      <div class="status-bar-stacked" aria-label="Distribusi status layanan lokal">
        <div class="seg-on" style="width:${onPct}%"></div>
        <div class="seg-off" style="width:${offPct}%"></div>
      </div>
      <div class="legend-list">
        <div class="legend-item">
          <span class="legend-label"><i class="legend-dot"></i>Active (On)</span>
          <b>${on} layanan (${onPct}%)</b>
        </div>
        <div class="legend-item">
          <span class="legend-label"><i class="legend-dot off"></i>Inactive (Off)</span>
          <b>${off} layanan (${offPct}%)</b>
        </div>
      </div>
    </div>`;
}

function renderLocalServices() {
  const rowsHost = $('#localRows');
  const cardsGrid = $('#localCardsGrid');
  const tableWrap = $('#localTableWrap');
  if (!rowsHost || !cardsGrid || !tableWrap) return;

  renderLocalStats();
  renderLocalLower();

  const list = state.localServices;
  const query = ($('#localSearch')?.value || '').trim().toLowerCase();
  const filter = state.localFilter || 'all';
  const rows = list.filter(service =>
    (!query || `${service.name} ${service.ip} ${service.port} ${service.protocol} ${service.route_path || ''} ${service.description}`.toLowerCase().includes(query)) &&
    (filter === 'all' || filter === service.status)
  );

  document.querySelectorAll('[data-local-filter]').forEach(btn => {
    const active = btn.dataset.localFilter === filter;
    btn.classList.toggle('active', active);
    btn.setAttribute('aria-selected', String(active));
  });
  document.querySelectorAll('[data-local-layout]').forEach(btn => {
    btn.classList.toggle('active', btn.dataset.localLayout === state.localLayout);
  });

  const isGrid = state.localLayout === 'grid';
  tableWrap.hidden = isGrid;
  cardsGrid.hidden = !isGrid;

  const emptyTitle = query || filter !== 'all' ? 'Layanan lokal tidak ditemukan' : 'Belum ada IP tersimpan';
  const emptyDesc = query || filter !== 'all'
    ? 'Coba ubah kata kunci pencarian atau pilih tab status lain.'
    : 'Klik "Tambah IP" untuk menyimpan nama, IP, dan port seperti Proxmox.';

  rowsHost.innerHTML = rows.length
    ? rows.map(service => {
        const endpoint = formatEndpoint(service);
        const url = serviceUrl(service);
        const proto = (service.protocol || 'http').toUpperCase();
        const isWeb = service.protocol === 'http' || service.protocol === 'https';
        const summary = checkSummary(service);
        const subText = service.route_path && isWeb
          ? `${service.route_path}${service.description ? ` · ${service.description}` : ''}`
          : (service.description || endpoint);
        return `
          <tr>
            <td>
              <button type="button" class="project-link" data-local-edit="${esc(service.id)}">
                <div class="project-thumb ${esc(localToneFor(service))}">${localIconFor(service)}</div>
                <div class="project-link-meta">
                  <strong>${esc(service.name)}</strong>
                  <small>
                    <span class="proto-chip ${isWeb ? '' : 'is-neutral'}">${esc(proto)}</span>
                    <span class="local-note-preview">${esc(subText)}</span>
                  </small>
                </div>
              </button>
            </td>
            <td>
              <div class="endpoint-inline">
                <code class="mono-text">${esc(service.ip)}</code>
                <button type="button" class="copy-app-id" data-copy-text="${esc(endpoint)}" data-copy-label="Endpoint" aria-label="Salin ${esc(endpoint)}" title="Salin ${esc(endpoint)}">${ICONS.copy}</button>
              </div>
            </td>
            <td>
              ${service.port ? `<span class="port-chip">${esc(service.port)}</span>` : '<span class="port-chip is-empty">—</span>'}
            </td>
            <td>
              <div class="due-wrap">
                <span class="status ${statusClass(service.status)}">${esc(statusLabel(service.status))}</span>
                <span class="due-hint ${service.status === 'Off' && service.last_checked_at ? 'overdue' : ''}" title="${service.last_checked_at ? `Terakhir dicek ${esc(recentTime(service.last_checked_at))}` : ''}">${esc(summary)}</span>
              </div>
            </td>
            <td style="text-align:right">
              <div class="row-inline-actions">
                ${url ? `<a class="open-url-btn" href="${esc(url)}" target="_blank" rel="noopener noreferrer" aria-label="Buka ${esc(url)}" title="Buka ${esc(url)}">${ICONS.externalLink}</a>` : ''}
                ${localRowMenuMarkup(service, 'ltbl')}
              </div>
            </td>
          </tr>`;
      }).join('')
    : `<tr><td colspan="5"><div class="empty"><div class="empty-icon">${ICONS.server}</div><b>${emptyTitle}</b>${emptyDesc}</div></td></tr>`;

  cardsGrid.innerHTML = rows.length
    ? rows.map(service => {
        const endpoint = formatEndpoint(service);
        const url = serviceUrl(service);
        const proto = (service.protocol || 'http').toUpperCase();
        const summary = checkSummary(service);
        return `
          <article class="project-card">
            <div class="project-card-top">
              <div class="project-thumb ${esc(localToneFor(service))}">${localIconFor(service)}</div>
              <div class="project-card-top-right">
                <span class="status ${statusClass(service.status)}">${esc(statusLabel(service.status))}</span>
                ${localRowMenuMarkup(service, 'lcrd')}
              </div>
            </div>
            <button type="button" class="project-card-body" data-local-edit="${esc(service.id)}">
              <h3>${esc(service.name)}</h3>
              <span class="project-card-client">${esc(proto)} · IP ${esc(service.ip)}${service.port ? ` · Port ${esc(service.port)}` : ''}</span>
              <p class="project-card-desc">${service.description ? esc(service.description) : 'Klik untuk mengedit detail atau menambahkan catatan layanan.'}</p>
            </button>
            <div class="project-card-id">
              <code title="${esc(endpoint)}">${esc(endpoint)}</code>
              <button type="button" class="copy-app-id" data-copy-text="${esc(endpoint)}" data-copy-label="Endpoint" aria-label="Salin ${esc(endpoint)}" title="Salin ${esc(endpoint)}">${ICONS.copy}</button>
            </div>
            <div class="project-card-foot">
              <div class="due-wrap">
                <span class="due">Port ${esc(service.port || '—')}</span>
                <span class="due-hint ${service.status === 'Off' && service.last_checked_at ? 'overdue' : ''}">${esc(summary)}</span>
              </div>
              ${url
                ? `<a class="card-open-link" href="${esc(url)}" target="_blank" rel="noopener noreferrer"><span>Buka</span>${ICONS.externalLink}</a>`
                : `<button type="button" class="card-open-link" data-local-check="${esc(service.id)}"><span>Cek</span>${ICONS.refresh}</button>`}
            </div>
          </article>`;
      }).join('')
    : `<div class="project-cards-empty"><div class="empty"><div class="empty-icon">${ICONS.server}</div><b>${emptyTitle}</b>${emptyDesc}</div></div>`;

  const resultCount = $('#localResultCount');
  if (resultCount) resultCount.textContent = `Menampilkan ${rows.length} dari ${list.length} layanan lokal`;
}

function renderPage(view, push = false) {
  state.detailId = null;
  if (push && location.pathname !== routePath(view)) history.pushState({}, '', routePath(view));
  state.view = view;
  const host = $('#otherView');
  const titles = {
    overview: 'Overview',
    projects: 'Projects',
    'local-development': 'Local Development',
    calendar: 'Calendar',
    settings: 'Settings',
    profile: 'Profile',
  };
  document.title = `${titles[view] || 'Workspace'} — Elyvienne`;
  document.querySelectorAll('.nav [data-view]').forEach(button => button.classList.toggle('active', button.dataset.view === view));
  $('#projectsView').hidden = view !== 'projects';
  host.hidden = view === 'projects';
  $('#projectDetailView').hidden = true;
  setCrumb(['<span>Workspace</span>', `<b>${esc(titles[view] || 'Projects')}</b>`]);
  if (view === 'projects') return;
  if (view === 'overview') renderOverview();
  else if (view === 'local-development') renderLocalServices();
  else if (view === 'calendar') renderCalendar();
  else if (view === 'profile') renderProfile();
  else renderSettings();
}

function renderProjectDetail(id) {
  const project = state.projects.find(item => item.id === String(id));
  if (!project) {
    if (!$('#projectRows')) { location.replace('/projects'); return; }
    state.detailId = null;
    renderPage('projects');
    return;
  }
  state.view = 'detail';
  document.title = `${project.name} — Elyvienne`;
  $('#projectsView').hidden = true;
  $('#otherView').hidden = true;
  const host = $('#projectDetailView');
  host.hidden = false;
  document.querySelectorAll('.nav [data-view]').forEach(button => button.classList.toggle('active', button.dataset.view === 'projects'));
  setCrumb(['<span>Workspace</span>', '<button type="button" class="crumb-projects" data-detail-back>Projects</button>', `<b>${esc(project.name)}</b>`]);

  const related = state.activities.filter(item => item.target === project.name || item.target === project.id).slice(0, 6);
  const meta = dueMeta(project.due);

  host.innerHTML = `
    <button type="button" class="detail-back" data-detail-back>${ICONS.arrowLeft}<span>Kembali ke Projects</span></button>

    <section class="detail-hero">
      <div class="detail-hero-left">
        <div class="project-thumb ${esc(project.tone)}">${iconFor(project.name)}</div>
        <div>
          <div class="detail-title-row">
            <h1>${esc(project.name)}</h1>
            <span class="status ${statusClass(project.status)}">${esc(statusLabel(project.status))}</span>
          </div>
          <div class="detail-submeta">
            <span>${esc(project.client)}</span>
            <span class="sep">·</span>
            <span>${esc(project.category || 'Design & Development')}</span>
            <span class="sep">·</span>
            <span>Deadline ${esc(dateLabel(project.due))}</span>
          </div>
        </div>
      </div>
      <div class="detail-actions">
        <button type="button" class="primary edit-project-button" data-edit-detail="${esc(project.id)}">${ICONS.edit}<span>Edit Project</span></button>
      </div>
    </section>

    <div class="detail-layout">
      <div class="detail-main">
        <section class="detail-section">
          <div class="detail-section-head">
            <h2>Ringkasan project</h2>
          </div>
          <div class="detail-description">${project.description ? esc(project.description) : '<span style="color:var(--muted-2)">Belum ada catatan atau deskripsi untuk project ini. Tambahkan melalui tombol Edit Project.</span>'}</div>
        </section>

        <section class="detail-section">
          <div class="detail-section-head">
            <h2>Aktivitas project</h2>
          </div>
          <div class="activity-list">
            ${related.length ? renderActivity(related) : '<p style="color:var(--muted);font-size:13px;margin:0">Belum ada aktivitas tercatat untuk project ini.</p>'}
          </div>
        </section>
      </div>

      <aside class="props-card" aria-label="Informasi project">
        <div class="props-head">Properties</div>
        <div class="props-list">
          <div class="prop-row">
            <span class="prop-label">APP ID</span>
            <div class="app-id-box">
              <strong class="app-id">${esc(project.id)}</strong>
              <button type="button" class="copy-app-id" data-copy-app-id="${esc(project.id)}" aria-label="Salin APP ID" title="Salin APP ID">${ICONS.copy}</button>
            </div>
          </div>
          <div class="prop-row inline">
            <span class="prop-label">Status</span>
            <span class="status ${statusClass(project.status)}">${esc(statusLabel(project.status))}</span>
          </div>
          <div class="prop-row inline">
            <span class="prop-label">Client</span>
            <span class="prop-value">${esc(project.client)}</span>
          </div>
          <div class="prop-row inline">
            <span class="prop-label">Deadline</span>
            <span class="prop-value">
              ${esc(dateLabel(project.due))}
              ${meta.text ? `<span class="due-hint ${meta.cls}" style="display:block;font-weight:500">${esc(meta.text)}</span>` : ''}
            </span>
          </div>
          <div class="prop-row inline">
            <span class="prop-label">Kategori</span>
            <span class="prop-value">${esc(project.category || 'Design & Development')}</span>
          </div>
          <div class="prop-row inline">
            <span class="prop-label">Dibuat</span>
            <span class="prop-value">${esc(formatTimestamp(project.created_at))}</span>
          </div>
          <div class="prop-row inline">
            <span class="prop-label">Diperbarui</span>
            <span class="prop-value">${esc(formatTimestamp(project.updated_at))}</span>
          </div>
        </div>
      </aside>
    </div>

    <section class="danger-zone">
      <div class="danger-zone-head">
        <h2>Danger zone</h2>
        <span>Aksi sensitif project</span>
      </div>
      <div class="danger-row">
        <div>
          <strong>${project.status === 'On' ? 'Nonaktifkan project' : 'Aktifkan project'}</strong>
          <p>${project.status === 'On' ? 'Ubah status project menjadi Inactive (Off) tanpa menghapus data.' : 'Ubah status project menjadi Active (On) agar berjalan kembali.'}</p>
        </div>
        <button type="button" class="secondary" data-toggle-status="${esc(project.id)}">${ICONS.power}<span>${project.status === 'On' ? 'Deactivate project' : 'Activate project'}</span></button>
      </div>
      <div class="danger-row">
        <div>
          <strong>Arsipkan project</strong>
          <p>Sembunyikan project dari daftar utama dan overview, data tetap tersimpan.</p>
        </div>
        <button type="button" class="secondary" data-archive-project="${esc(project.id)}" ${project.archived ? 'disabled' : ''}>${ICONS.archive}<span>${project.archived ? 'Project archived' : 'Archive project'}</span></button>
      </div>
      <div class="danger-row">
        <div>
          <strong>Hapus project secara permanen</strong>
          <p>Tindakan ini tidak dapat dibatalkan dan akan menghapus seluruh data project.</p>
        </div>
        <button type="button" class="danger-button" data-delete-detail="${esc(project.id)}">${ICONS.trash}<span>Delete project</span></button>
      </div>
    </section>`;
}

function openProjectModal(project = null) {
  state.editing = project?.id ?? null;
  const form = $('#projectForm');
  if (!form) return;
  form.reset();
  $('#modalTitle').textContent = project ? 'Edit project' : 'Tambah project';
  form.querySelector('[name="status"]')?.closest('.field')?.remove();
  if (project) {
    const field = document.createElement('div');
    field.className = 'field';
    field.innerHTML = '<label for="status">Status</label><select id="status" name="status"><option value="Off">Inactive (Off)</option><option value="On">Active (On)</option></select>';
    const grid = form.querySelector('.form-grid');
    grid.insertBefore(field, grid.children[2]);
    form.elements.status.value = project.status;
    form.elements.name.value = project.name;
    form.elements.client.value = project.client;
    form.elements.due.value = project.due.slice(0, 10);
    form.elements.description.value = project.description || '';
  }
  $('#modalBackdrop').classList.add('show');
  setTimeout(() => form.elements.name.focus(), 40);
}

function closeModal() {
  $('#modalBackdrop')?.classList.remove('show');
}

function openLocalModal(service = null) {
  state.editingLocal = service?.id ?? null;
  const form = $('#localForm');
  if (!form) return;
  form.reset();
  const title = $('#localModalTitle'), submitBtn = $('#localSubmitBtn');
  if (title) title.textContent = service ? 'Edit IP' : 'Tambah IP';
  if (submitBtn) {
    submitBtn.disabled = false;
    submitBtn.textContent = service ? 'Simpan & cek' : 'Simpan & cek';
  }
  if (service) {
    form.elements.name.value = service.name || '';
    form.elements.ip.value = service.ip || '';
    form.elements.port.value = service.port || '';
    form.elements.protocol.value = service.protocol || 'http';
    if (form.elements.route_path) form.elements.route_path.value = service.route_path || '';
    form.elements.description.value = service.description || '';
  } else {
    form.elements.protocol.value = 'http';
  }
  $('#localModalBackdrop')?.classList.add('show');
  setTimeout(() => form.elements.name.focus(), 40);
}

function closeLocalModal() {
  $('#localModalBackdrop')?.classList.remove('show');
}

function closeMenus() {
  document.querySelectorAll('.row-menu').forEach(node => node.classList.remove('open'));
  const menu = $('#userMenu'), btn = $('#userMenuButton');
  if (menu) menu.hidden = true;
  if (btn) btn.setAttribute('aria-expanded', 'false');
}

// Page-specific handlers for Projects page
if ($('#projectRows')) {
  $('#search')?.addEventListener('input', renderProjects);
  $('#projectsView')?.addEventListener('click', async event => {
    const filterBtn = event.target.closest('[data-filter]');
    if (filterBtn) {
      state.filter = filterBtn.dataset.filter;
      renderProjects();
      return;
    }
    const layoutBtn = event.target.closest('[data-layout]');
    if (layoutBtn) {
      state.layout = layoutBtn.dataset.layout;
      try { localStorage.setItem('elyvienne_projects_layout', state.layout); } catch {}
      renderProjects();
      return;
    }
    const menu = event.target.closest('[data-menu]');
    if (menu) {
      const target = $(`#menu-${menu.dataset.menu}`);
      const wasOpen = target?.classList.contains('open');
      document.querySelectorAll('.row-menu').forEach(node => node.classList.remove('open'));
      if (target && !wasOpen) target.classList.add('open');
      return;
    }
    const edit = event.target.closest('[data-edit]');
    if (edit) {
      closeMenus();
      openProjectModal(state.projects.find(project => project.id === edit.dataset.edit));
      return;
    }
    const toggle = event.target.closest('[data-toggle-row]');
    if (toggle) {
      closeMenus();
      const project = state.projects.find(item => item.id === toggle.dataset.toggleRow);
      if (!project) return;
      try {
        const nextStatus = project.status === 'On' ? 'Off' : 'On';
        await api(`/api/projects/${project.id}/status`, { method: 'POST', body: JSON.stringify({ status: nextStatus }) });
        await refresh();
        toast(`Project diubah ke ${statusLabel(nextStatus)}`);
      } catch (error) {
        toast(error.message, true);
      }
      return;
    }
    const remove = event.target.closest('[data-delete]');
    if (remove) {
      closeMenus();
      if (!confirm('Hapus project ini secara permanen?')) return;
      try {
        await api(`/api/projects/${remove.dataset.delete}`, { method: 'DELETE' });
        await refresh();
        toast('Project berhasil dihapus');
      } catch (error) {
        toast(error.message, true);
      }
    }
  });
}

// Page-specific handlers for Local Development page
if ($('#localRows')) {
  $('#localSearch')?.addEventListener('input', renderLocalServices);
  $('#localCheckAllBtn')?.addEventListener('click', () => checkAllLocalServices({ silent: false }));
  $('#localAddBtn')?.addEventListener('click', () => openLocalModal());
  $('#localCloseModal')?.addEventListener('click', closeLocalModal);
  $('#localCancelModal')?.addEventListener('click', closeLocalModal);
  $('#localModalBackdrop')?.addEventListener('click', event => { if (event.target.id === 'localModalBackdrop') closeLocalModal(); });
  $('#localForm')?.addEventListener('submit', async event => {
    event.preventDefault();
    const form = event.currentTarget, values = new FormData(form);
    const submitBtn = $('#localSubmitBtn');
    const body = {
      name: String(values.get('name') || '').trim(),
      ip: String(values.get('ip') || '').trim(),
      port: String(values.get('port') || '').trim(),
      protocol: String(values.get('protocol') || 'http').trim().toLowerCase(),
      route_path: String(values.get('route_path') || '').trim(),
      description: String(values.get('description') || '').trim(),
    };
    if (submitBtn) {
      submitBtn.disabled = true;
      submitBtn.textContent = 'Mengecek route...';
    }
    try {
      const editing = Boolean(state.editingLocal);
      const saved = editing
        ? await api(`/api/local-services/${state.editingLocal}`, { method: 'PUT', body: JSON.stringify(body) })
        : await api('/api/local-services', { method: 'POST', body: JSON.stringify(body) });
      closeLocalModal();
      await refresh();
      toast(`${saved.name}: ${statusLabel(saved.status)} (${checkSummary(saved)})`);
    } catch (error) {
      toast(error.message, true);
    } finally {
      if (submitBtn) {
        submitBtn.disabled = false;
        submitBtn.textContent = 'Simpan & cek';
      }
    }
  });
  $('#otherView')?.addEventListener('click', async event => {
    if (event.target.closest('.row-menu-link')) {
      closeMenus();
      return;
    }
    const filterBtn = event.target.closest('[data-local-filter]');
    if (filterBtn) {
      state.localFilter = filterBtn.dataset.localFilter;
      renderLocalServices();
      return;
    }
    const layoutBtn = event.target.closest('[data-local-layout]');
    if (layoutBtn) {
      state.localLayout = layoutBtn.dataset.localLayout;
      try { localStorage.setItem('elyvienne_local_layout', state.localLayout); } catch {}
      renderLocalServices();
      return;
    }
    const menu = event.target.closest('[data-local-menu]');
    if (menu) {
      const target = $(`#menu-${menu.dataset.localMenu}`);
      const wasOpen = target?.classList.contains('open');
      document.querySelectorAll('.row-menu').forEach(node => node.classList.remove('open'));
      if (target && !wasOpen) target.classList.add('open');
      return;
    }
    const checkOne = event.target.closest('[data-local-check]');
    if (checkOne) {
      closeMenus();
      const id = checkOne.dataset.localCheck;
      try {
        const updated = await api(`/api/local-services/${id}/check`, { method: 'POST' });
        state.localServices = state.localServices.map(item => item.id === id ? updated : item);
        renderLocalServices();
        toast(`${updated.name}: ${statusLabel(updated.status)} (${checkSummary(updated)})`);
      } catch (error) {
        toast(error.message, true);
      }
      return;
    }
    const edit = event.target.closest('[data-local-edit]');
    if (edit) {
      closeMenus();
      openLocalModal(state.localServices.find(item => item.id === edit.dataset.localEdit));
      return;
    }
    const remove = event.target.closest('[data-local-delete]');
    if (remove) {
      closeMenus();
      if (!confirm('Hapus layanan lokal ini secara permanen?')) return;
      try {
        await api(`/api/local-services/${remove.dataset.localDelete}`, { method: 'DELETE' });
        await refresh();
        toast('Layanan lokal berhasil dihapus');
      } catch (error) {
        toast(error.message, true);
      }
    }
  });
}

// Global handlers for Overview, Calendar, Settings, Profile (#otherView)
$('#otherView')?.addEventListener('click', async event => {
  const month = event.target.closest('[data-month]');
  if (month) {
    state.month = month.dataset.month === 'today'
      ? new Date()
      : new Date(state.month.getFullYear(), state.month.getMonth() + Number(month.dataset.month), 1);
    renderCalendar();
    return;
  }
  const toggle = event.target.closest('[data-setting]');
  if (toggle) {
    const key = toggle.dataset.setting, previous = state.settings[key];
    state.settings[key] = !previous;
    toggle.classList.toggle('on', state.settings[key]);
    toggle.setAttribute('aria-pressed', String(state.settings[key]));
    try {
      await api('/api/settings', { method: 'PUT', body: JSON.stringify(state.settings) });
      toast('Preferensi diperbarui');
    } catch (error) {
      state.settings[key] = previous;
      toggle.classList.toggle('on', previous);
      toggle.setAttribute('aria-pressed', String(previous));
      toast(error.message, true);
    }
    return;
  }
  const tab = event.target.closest('[data-settings-tab]');
  if (tab) renderSettingsTab(tab.dataset.settingsTab);
});

$('#otherView')?.addEventListener('submit', async event => {
  if (event.target.id !== 'settingsForm') return;
  event.preventDefault();
  const settings = { ...state.settings, ...Object.fromEntries(new FormData(event.target)) };
  try {
    await api('/api/settings', { method: 'PUT', body: JSON.stringify(settings) });
    state.settings = settings;
    renderStats();
    toast('Pengaturan berhasil disimpan');
  } catch (error) {
    toast(error.message, true);
  }
});

// Single global handler for Project Detail view
$('#projectDetailView')?.addEventListener('click', async event => {
  if (event.target.closest('[data-detail-back]')) {
    location.assign('/projects');
    return;
  }
  const edit = event.target.closest('[data-edit-detail]');
  if (edit) {
    const project = state.projects.find(item => item.id === edit.dataset.editDetail);
    if (project) openProjectModal(project);
    return;
  }
  const remove = event.target.closest('[data-delete-detail]');
  if (remove) {
    if (!confirm('Hapus project ini secara permanen?')) return;
    try {
      await api(`/api/projects/${remove.dataset.deleteDetail}`, { method: 'DELETE' });
      location.assign('/projects');
    } catch (error) {
      toast(error.message, true);
    }
    return;
  }
  const archive = event.target.closest('[data-archive-project]');
  if (archive) {
    const project = state.projects.find(item => item.id === archive.dataset.archiveProject);
    if (!project || project.archived) return;
    if (!confirm('Arsipkan project ini?')) return;
    try {
      await api(`/api/projects/${project.id}/archive`, { method: 'POST' });
      location.assign('/projects');
    } catch (error) {
      toast(error.message, true);
    }
    return;
  }
  const toggle = event.target.closest('[data-toggle-status]');
  if (toggle) {
    const project = state.projects.find(item => item.id === toggle.dataset.toggleStatus);
    if (!project) return;
    try {
      await api(`/api/projects/${project.id}/status`, {
        method: 'POST',
        body: JSON.stringify({ status: project.status === 'On' ? 'Off' : 'On' }),
      });
      location.reload();
    } catch (error) {
      toast(error.message, true);
    }
  }
});

// Modal handlers
$('#closeModal')?.addEventListener('click', closeModal);
$('#cancelModal')?.addEventListener('click', closeModal);
$('#modalBackdrop')?.addEventListener('click', event => { if (event.target.id === 'modalBackdrop') closeModal(); });
$('#projectForm')?.addEventListener('submit', async event => {
  event.preventDefault();
  const form = event.currentTarget, values = new FormData(form);
  const body = {
    name: values.get('name').trim(),
    client: values.get('client').trim(),
    due: values.get('due'),
    description: values.get('description') || '',
    category: 'Design & Development',
  };
  if (state.editing) body.status = values.get('status');
  try {
    const editing = Boolean(state.editing);
    if (editing) await api(`/api/projects/${state.editing}`, { method: 'PUT', body: JSON.stringify(body) });
    else await api('/api/projects', { method: 'POST', body: JSON.stringify(body) });
    closeModal();
    if (editing && state.view === 'detail') location.reload();
    else await refresh();
    toast(editing ? 'Project berhasil diperbarui' : 'Project berhasil ditambahkan');
  } catch (error) {
    toast(error.message, true);
  }
});

// Global navigation, copy button, menus, shortcuts
document.querySelectorAll('.nav [data-view]').forEach(button => {
  button.addEventListener('click', () => location.assign(routePath(button.dataset.view)));
});

document.addEventListener('click', async event => {
  const copy = event.target.closest('[data-copy-app-id]');
  if (copy) {
    try {
      await navigator.clipboard.writeText(copy.dataset.copyAppId);
      copy.classList.add('copied');
      copy.innerHTML = ICONS.check;
      toast('APP ID berhasil disalin');
      setTimeout(() => {
        copy.classList.remove('copied');
        copy.innerHTML = ICONS.copy;
      }, 1600);
    } catch {
      toast('Gagal menyalin APP ID', true);
    }
    return;
  }
  const copyText = event.target.closest('[data-copy-text]');
  if (copyText) {
    const label = copyText.dataset.copyLabel || 'Teks';
    const isIconBtn = copyText.classList.contains('copy-app-id');
    try {
      await navigator.clipboard.writeText(copyText.dataset.copyText);
      if (isIconBtn) {
        copyText.classList.add('copied');
        copyText.innerHTML = ICONS.check;
        setTimeout(() => {
          copyText.classList.remove('copied');
          copyText.innerHTML = ICONS.copy;
        }, 1600);
      } else {
        closeMenus();
      }
      toast(`${label} berhasil disalin`);
    } catch {
      toast(`Gagal menyalin ${label}`, true);
    }
    return;
  }
  if (event.target.closest('#addBtn')) { openProjectModal(); return; }
  const open = event.target.closest('[data-open-project]');
  if (open) { location.assign(`/projects/${open.dataset.openProject}`); return; }
  const goto = event.target.closest('[data-goto]');
  if (goto) { closeMenus(); location.assign(routePath(goto.dataset.goto)); return; }
  if (!event.target.closest('.row-actions')) document.querySelectorAll('.row-menu').forEach(node => node.classList.remove('open'));
  if (!event.target.closest('#userMenuButton') && !event.target.closest('#userMenu')) {
    const menu = $('#userMenu'), btn = $('#userMenuButton');
    if (menu) menu.hidden = true;
    if (btn) btn.setAttribute('aria-expanded', 'false');
  }
});

document.addEventListener('keydown', event => {
  if (event.key === 'Escape') {
    closeMenus();
    closeModal();
    closeLocalModal();
    return;
  }
  if (event.key === '/' && !event.metaKey && !event.ctrlKey && !event.altKey) {
    const tag = document.activeElement?.tagName;
    if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT') return;
    const search = $('#search') || $('#localSearch');
    if (search) {
      event.preventDefault();
      search.focus();
    }
  }
});

const todayEl = $('#today');
if (todayEl) todayEl.textContent = new Intl.DateTimeFormat('id-ID', { weekday: 'short', day: 'numeric', month: 'short', year: 'numeric' }).format(new Date());

$('#userMenuButton')?.addEventListener('click', () => {
  const menu = $('#userMenu'), open = menu.hidden;
  menu.hidden = !open;
  $('#userMenuButton').setAttribute('aria-expanded', String(open));
});

$('#logoutBtn')?.addEventListener('click', async () => {
  try { await api('/api/auth/logout', { method: 'POST' }); } finally { location.assign('/login'); }
});

$('.crumb')?.addEventListener('click', event => {
  if (event.target.closest('[data-detail-back]')) location.assign('/projects');
});

window.addEventListener('popstate', () => location.reload());
boot();
