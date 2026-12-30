import { version } from '../package.json';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import {
  cleanup,
  render,
  screen,
  waitFor,
  fireEvent,
  within,
} from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import type { Command, Snapshot, Task } from './lib/api';
import App from './App.svelte';

const mocked = vi.hoisted(() => ({
  invoke: vi.fn(),
  listen: vi.fn(async () => () => {}),
  hide: vi.fn(),
}));
vi.mock('@tauri-apps/api/core', () => ({
  isTauri: () => true,
  invoke: mocked.invoke,
}));
vi.mock('@tauri-apps/api/event', () => ({ listen: mocked.listen }));
vi.mock('@tauri-apps/api/window', () => ({
  getCurrentWindow: () => ({ hide: mocked.hide }),
}));
const task: Task = {
  id: '01TEST',
  title: 'Read a chapter',
  notes: '',
  status: 'todo',
  priority: 2,
  energy: 'low',
  est_min: 30,
  actual_min: 0,
  due_at: null,
  planned_day: '2026-11-02',
  scheduled_start: null,
  scheduled_end: null,
  parent_id: null,
  project_id: null,
  goal_id: null,
  dsa_problem_id: null,
  recurrence_rule: null,
  tags: ['#college'],
  carried_count: 0,
  created_at: '2026-11-02T00:00:00Z',
  completed_at: null,
  deleted_at: null,
  reminded_at: null,
};
let snapshot: Snapshot;
beforeEach(() => {
  vi.clearAllMocks();
  snapshot = {
    tasks: [structuredClone(task)],
    recurrence_previews: [],
    settings: {
      providers: [],
      voice_typing: false,
      timezone: 'UTC',
      max_tasks: 8,
      max_minutes: 360,
      work_start: 9,
      work_end: 18,
      bridge_enabled: false,
      bridge_port: 8765,
      bridge_token: '',
      autostart: false,
      onboarded: true,
      exam_day_new_task_cap: 0,
      day_before_exam_capacity_pct: 50,
      prep_window_days: 5,
      non_study_cap_in_prep_pct: 60,
      heavy_day_threshold_pct: 85,
      calibrate_estimates: true,
      calibration_min_samples: 5,
    },
    today: '2026-11-02',
    capacity: {
      count: 1,
      minutes: 30,
      over_count: false,
      over_minutes: false,
      available_minutes: 450,
      schedule_minutes: 0,
      cap_minutes: 480,
    },
    tags: ['#college'],
    projects: [],
    goals: [],
    goal_progress: [],
    templates: [],
    saved_filters: [],
    dsa_problems: [],
    dsa_topics: [],
    subjects: [],
    syllabus_items: [],
    deadlines: [],
    focus_sessions: [],
    active_focus: null,
    habits: [],
    habit_streaks: [],
    daily_reviews: [],
    weekly_stats: {
      week_start: '2026-10-27',
      completed: 0,
      created: 0,
      carried: 0,
      focus_minutes: 0,
      estimate_accuracy: 0,
      measured: 0,
      tag_stats: [],
    },
    schedule_items: [],
    today_occurrences: [],
    week_occurrences: [],
    terms: [],
    active_term: null,
    academic_events: [],
    day_status: {
      date: '2026-11-02',
      status: 'normal',
      available_min: 480,
      used_min: 30,
      reasons: [],
    },
    upcoming_exams: [],
    conflicts: [],
  };
  mocked.invoke.mockImplementation(
    async (_name: string, args: { command: Command }) => {
      if (args.command.command === 'snapshot')
        return { type: 'snapshot', data: structuredClone(snapshot) };
      if (args.command.command === 'complete_task')
        snapshot.tasks[0].status = 'done';
      return { type: 'task', data: structuredClone(task) };
    },
  );
});
afterEach(cleanup);
describe('desktop task flows', () => {
  it('shows shortcut mappings in Find a command and closes with Escape', async () => {
    const user = userEvent.setup();
    render(App);
    await user.click(await screen.findByRole('button', { name: /Find a command/i }));
    const dialog = screen.getByRole('dialog', { name: 'Command palette' });
    const shortcuts = within(dialog).getByRole('region', { name: 'Keyboard shortcuts' });
    expect(Array.from(shortcuts.querySelectorAll('dt'), (term) => [
      term.textContent, term.nextElementSibling?.textContent,
    ])).toEqual([
      ['Navigation palette', 'Ctrl/Cmd + K'],
      ['Quick capture from another app', 'Ctrl/Cmd + Shift + Space'],
      ['Focus capture', 'N'],
      ['Focus search', '/'],
      ['Select next task', 'J'],
      ['Select previous task', 'K'],
      ['Complete or reopen selected task', 'X'],
      ['Edit selected task', 'E'],
      ['Close current dialog', 'Esc'],
    ]);
    await user.keyboard('{Escape}');
    expect(dialog.isConnected).toBe(false);
  });

  it('counts upcoming repeats and shows them as read-only in Planner', async () => {
    snapshot.recurrence_previews = [{ task_id: task.id, title: task.title, day: '2026-11-05' }];
    const user = userEvent.setup();
    render(App);
    await screen.findByText(task.title);
    await user.click(screen.getByRole('button', { name: /Planner/ }));
    await user.click(screen.getByRole('button', { name: /Thu.*1 task/i }));
    expect(screen.getByText(/Repeat preview/)).toBeTruthy();
    expect(screen.getByText(task.title).closest('[role="listitem"]')?.querySelector('button')).toBeNull();
    expect(screen.queryByText('A little space to think.')).toBeNull();
  });
  it('keeps unscheduled todo tasks reachable in the inbox', async () => {
    snapshot.tasks[0].planned_day = null;
    const user = userEvent.setup();
    render(App);
    await screen.findByText('A little space to think.');
    await user.click(screen.getByRole('button', { name: /▣Inbox/ }));
    expect(await screen.findByText('Read a chapter')).toBeTruthy();
  });
  it('sends capture unchanged to Rust and clears it only after success', async () => {
    const user = userEvent.setup();
    render(App);
    await screen.findByText('Read a chapter');
    await user.type(
      screen.getByLabelText('Quick add task'),
      'Write tests #work p1 45m tomorrow',
    );
    await user.click(screen.getByRole('button', { name: /Add task/ }));
    await waitFor(() =>
      expect(mocked.invoke).toHaveBeenCalledWith('dispatch', {
        command: {
          command: 'create_task',
          input: { text: 'Write tests #work p1 45m tomorrow', parent_id: null },
        },
      }),
    );
    await waitFor(() =>
      expect(
        (screen.getByLabelText('Quick add task') as HTMLInputElement).value,
      ).toBe(''),
    );
  });
  it('preserves failed capture and presents the command error', async () => {
    const user = userEvent.setup();
    render(App);
    await screen.findByText('Read a chapter');
    mocked.invoke.mockImplementation(
      async (_name: string, args: { command: Command }) => {
        if (args.command.command === 'create_task')
          throw new Error('Invalid date');
        return { type: 'snapshot', data: snapshot };
      },
    );
    await user.type(screen.getByLabelText('Quick add task'), 'Read 2026-02-30');
    await user.click(screen.getByRole('button', { name: /Add task/ }));
    await screen.findByRole('alert');
    expect(screen.getByRole('alert').textContent).toContain('Invalid date');
    expect(
      (screen.getByLabelText('Quick add task') as HTMLInputElement).value,
    ).toBe('Read 2026-02-30');
  });
  it('completes a task and removes it from Today', async () => {
    const user = userEvent.setup();
    render(App);
    await screen.findByText('Read a chapter');
    await user.click(
      screen.getByRole('button', { name: 'Complete Read a chapter' }),
    );
    await waitFor(() =>
      expect(screen.queryByText('Read a chapter')).toBeNull(),
    );
    expect(mocked.invoke).toHaveBeenCalledWith('dispatch', {
      command: {
        command: 'complete_task',
        input: { id: task.id, completed: true },
      },
    });
  });
  it('stages time-block edits without writing until Save', async () => {
    const user = userEvent.setup();
    render(App);
    await screen.findByText('Read a chapter');
    await user.click(
      screen.getByRole('button', { name: /Read a chapter.*#college/ }),
    );
    const input = screen.getByLabelText('Schedule task time');
    await fireEvent.input(input, { target: { value: '2026-11-02T11:00' } });
    expect(
      mocked.invoke.mock.calls.some(
        ([, args]) => args.command.command === 'reschedule_task',
      ),
    ).toBe(false);
    await user.click(screen.getByRole('button', { name: 'Close' }));
    expect(screen.queryByRole('dialog')).toBeNull();
  });
  it('saves details and time block through one atomic command', async () => {
    const user = userEvent.setup();
    render(App);
    await screen.findByText('Read a chapter');
    await user.click(
      screen.getByRole('button', { name: /Read a chapter.*#college/ }),
    );
    await fireEvent.input(screen.getByLabelText('Schedule task time'), {
      target: { value: '2026-11-02T11:00' },
    });
    await user.click(screen.getByRole('button', { name: 'Save changes' }));
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    const writes = mocked.invoke.mock.calls.filter(
      ([, args]) => args.command.command !== 'snapshot',
    );
    expect(writes).toHaveLength(1);
    expect(writes[0][1].command).toMatchObject({
      command: 'update_task',
      input: { id: task.id, scheduled_local: '2026-11-02T11:00' },
    });
  });
  it('does not invite duplicate capture when saving succeeds but refresh fails', async () => {
    const user = userEvent.setup();
    render(App);
    await screen.findByText('Read a chapter');
    mocked.invoke.mockImplementation(
      async (_name: string, args: { command: Command }) => {
        if (args.command.command === 'snapshot')
          throw new Error('Database temporarily unavailable');
        return { type: 'task', data: task };
      },
    );
    await user.type(screen.getByLabelText('Quick add task'), 'A new task');
    await user.click(screen.getByRole('button', { name: /Add task/ }));
    await waitFor(() =>
      expect(
        (screen.getByLabelText('Quick add task') as HTMLInputElement).value,
      ).toBe(''),
    );
    expect(screen.getByRole('alert').textContent).toContain('Saved, but');
  });
  it('creates a project and shows it in the Projects view', async () => {
    const user = userEvent.setup();
    render(App);
    await screen.findByText('Read a chapter');
    await user.click(screen.getByRole('button', { name: /Projects/ }));
    mocked.invoke.mockImplementation(
      async (_name: string, args: { command: Command }) => {
        if (args.command.command === 'snapshot')
          return { type: 'snapshot', data: structuredClone(snapshot) };
        if (args.command.command === 'create_project') {
          const project = {
            id: '01PROJECT',
            name: args.command.input.name,
            kind: 'coding' as const,
            repo_path: null,
            branch: null,
            status: 'active' as const,
            created_at: '2026-11-02T00:00:00Z',
            deleted_at: null,
          };
          snapshot.projects = [project];
          return { type: 'project', data: project };
        }
        return { type: 'task', data: structuredClone(task) };
      },
    );
    await user.type(screen.getByLabelText('Project name'), 'Dayboard');
    await user.click(screen.getByRole('button', { name: /Add project/ }));
    await waitFor(() =>
      expect(screen.getAllByText('Dayboard').length).toBeGreaterThan(0),
    );
    expect(mocked.invoke).toHaveBeenCalledWith('dispatch', {
      command: {
        command: 'create_project',
        input: {
          name: 'Dayboard',
          kind: 'coding',
          repo_path: null,
          branch: null,
        },
      },
    });
  });
  it('moves a project card between columns and keeps its status when saving fails', async () => {
    snapshot.projects = [
      {
        id: '01PROJECT',
        name: 'Coursework',
        kind: 'college',
        repo_path: null,
        branch: null,
        status: 'active',
        created_at: task.created_at,
        deleted_at: null,
      },
    ];
    snapshot.tasks[0].project_id = '01PROJECT';
    let fail = true;
    mocked.invoke.mockImplementation(
      async (_name: string, { command }: { command: Command }) => {
        if (command.command === 'set_task_status') {
          if (fail) throw new Error('Database temporarily unavailable');
          snapshot.tasks[0].status =
            command.input.status === 'inbox' ? 'todo' : command.input.status;
          return { type: 'task', data: structuredClone(snapshot.tasks[0]) };
        }
        return { type: 'snapshot', data: structuredClone(snapshot) };
      },
    );
    const user = userEvent.setup();
    render(App);
    await screen.findByText(task.title);
    await user.click(screen.getByRole('button', { name: /Projects/ }));
    await user.click(screen.getByRole('button', { name: /Coursework/ }));
    const statusIn = (column: string) =>
      within(screen.getByRole('group', { name: column })).getByRole(
        'combobox',
        { name: `Status for ${task.title}` },
      ) as HTMLSelectElement;

    await user.selectOptions(statusIn('Backlog'), 'doing');
    expect((await screen.findByRole('alert')).textContent).toContain(
      'Database temporarily unavailable',
    );
    expect(statusIn('Backlog').value).toBe('inbox');

    fail = false;
    for (const [from, to, status] of [
      ['Backlog', 'Doing', 'doing'],
      ['Doing', 'Done', 'done'],
      ['Done', 'Backlog', 'inbox'],
    ]) {
      await user.selectOptions(statusIn(from), status);
      await waitFor(() => expect(statusIn(to).value).toBe(status));
      expect(mocked.invoke).toHaveBeenCalledWith('dispatch', {
        command: { command: 'set_task_status', input: { id: task.id, status } },
      });
    }
  });
  it('imports a GitHub issue URL through the core command', async () => {
    const user = userEvent.setup();
    render(App);
    await screen.findByText('Read a chapter');
    await user.click(screen.getByRole('button', { name: /Projects/ }));
    await user.type(
      screen.getByLabelText('GitHub issue URL'),
      'https://github.com/acme/app/issues/7',
    );
    await user.click(screen.getByRole('button', { name: /Import issue/ }));
    await waitFor(() =>
      expect(mocked.invoke).toHaveBeenCalledWith('dispatch', {
        command: {
          command: 'import_issue',
          input: { url: 'https://github.com/acme/app/issues/7' },
        },
      }),
    );
  });
  it('adds a DSA problem in the Study view', async () => {
    const user = userEvent.setup();
    render(App);
    await screen.findByText('Read a chapter');
    await user.click(screen.getByRole('button', { name: /Study/ }));
    await user.type(screen.getByLabelText('DSA problem title'), 'Two Sum');
    await user.type(screen.getByLabelText('DSA topic'), 'arrays');
    await user.click(screen.getByRole('button', { name: /Add problem/ }));
    await waitFor(() =>
      expect(mocked.invoke).toHaveBeenCalledWith('dispatch', {
        command: {
          command: 'create_dsa_problem',
          input: {
            title: 'Two Sum',
            url: null,
            topic: 'arrays',
            difficulty: 'medium',
            platform: null,
            notes: '',
          },
        },
      }),
    );
  });
  it('logs a solved DSA problem with the chosen confidence', async () => {
    snapshot.dsa_problems = [
      {
        id: '01DSA',
        title: 'Two Sum',
        url: null,
        topic: 'arrays',
        difficulty: 'easy',
        platform: null,
        status: 'todo',
        confidence: 3,
        solved_at: null,
        next_review_at: null,
        review_stage: 0,
        notes: '',
        created_at: '2026-11-02T00:00:00Z',
        deleted_at: null,
      },
    ];
    const user = userEvent.setup();
    render(App);
    await screen.findByText('Read a chapter');
    await user.click(screen.getByRole('button', { name: /Study/ }));
    await user.click(screen.getByRole('button', { name: 'Log solved' }));
    await waitFor(() =>
      expect(mocked.invoke).toHaveBeenCalledWith('dispatch', {
        command: {
          command: 'solve_dsa_problem',
          input: { id: '01DSA', confidence: 3 },
        },
      }),
    );
  });
  it('creates a habit and saves a review in Insights', async () => {
    const user = userEvent.setup();
    render(App);
    await screen.findByText('Read a chapter');
    await user.click(screen.getByRole('button', { name: /Insights/ }));
    await user.type(screen.getByLabelText('Habit name'), 'Gym');
    await user.click(screen.getByRole('button', { name: /Add habit/ }));
    await waitFor(() =>
      expect(mocked.invoke).toHaveBeenCalledWith('dispatch', {
        command: {
          command: 'create_habit',
          input: { name: 'Gym', cadence_days: 1 },
        },
      }),
    );
    await user.type(screen.getByLabelText('Daily review note'), 'Shipped phase 5');
    await user.click(screen.getByRole('button', { name: 'Save review' }));
    await waitFor(() =>
      expect(mocked.invoke).toHaveBeenCalledWith('dispatch', {
        command: {
          command: 'save_daily_review',
          input: { day: '2026-11-02', note: 'Shipped phase 5' },
        },
      }),
    );
  });
  it('opens saved review notes and reveals older entries from Insights', async () => {
    const user = userEvent.setup();
    const reviews = Array.from({ length: 11 }, (_, index) => ({
      id: `review-${index}`,
      day: `2026-09-${20 - index}`,
      note: index === 10 ? 'Oldest saved note\nOne more thought' : `Saved note ${index}`,
      created_at: '2026-09-20T00:00:00Z',
      deleted_at: null,
    }));
    const defaultInvoke = mocked.invoke.getMockImplementation()!;
    mocked.invoke.mockImplementation(async (name, args) => {
      if (args.command.command === 'list_daily_reviews')
        return { type: 'reviews', data: reviews };
      return defaultInvoke(name, args);
    });
    render(App);
    await screen.findByText('Read a chapter');
    await user.click(screen.getByRole('button', { name: /Insights/ }));
    expect(mocked.invoke).not.toHaveBeenCalledWith('dispatch', {
      command: { command: 'list_daily_reviews' },
    });
    await user.click(screen.getByRole('button', { name: 'Review history' }));
    expect(await screen.findByText('Saved note 0')).toBeTruthy();
    expect(screen.getByText('2026-09-20')).toBeTruthy();
    expect(screen.queryByText(/Oldest saved note/)).toBeNull();
    await user.click(screen.getByRole('button', { name: 'Show older reviews' }));
    expect(screen.getByText(/Oldest saved note/).textContent).toBe(
      'Oldest saved note\nOne more thought',
    );
    expect(screen.getByText('2026-09-10')).toBeTruthy();
  });
  it('saves a recurrence rule from the task editor', async () => {
    const user = userEvent.setup();
    render(App);
    await screen.findByText('Read a chapter');
    await user.click(
      screen.getByRole('button', { name: /Read a chapter.*#college/ }),
    );
    await user.selectOptions(screen.getByLabelText('Repeats'), 'daily');
    await user.click(screen.getByRole('button', { name: 'Save changes' }));
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    const writes = mocked.invoke.mock.calls.filter(
      ([, args]) => args.command.command === 'update_task',
    );
    expect(writes).toHaveLength(1);
    expect(writes[0][1].command).toMatchObject({
      command: 'update_task',
      input: { recurrence_rule: 'daily' },
    });
  });
  it('dismisses the first-run welcome card', async () => {
    snapshot.settings.onboarded = false;
    const user = userEvent.setup();
    render(App);
    await screen.findByText('Welcome to Daybridge');
    mocked.invoke.mockImplementation(
      async (_name: string, args: { command: Command }) => {
        if (args.command.command === 'save_settings') {
          snapshot.settings = args.command.input;
          return { type: 'settings', data: snapshot.settings };
        }
        return { type: 'snapshot', data: structuredClone(snapshot) };
      },
    );
    await user.click(screen.getByRole('button', { name: 'Got it' }));
    await waitFor(() =>
      expect(screen.queryByText('Welcome to Daybridge')).toBeNull(),
    );
  });
  it('saves a filter for an explicit view and applies it', async () => {
    const user = userEvent.setup();
    render(App);
    await screen.findByText('Read a chapter');
    await user.click(screen.getByRole('button', { name: /Projects/ }));
    mocked.invoke.mockImplementation(
      async (_name: string, args: { command: Command }) => {
        if (args.command.command === 'snapshot')
          return { type: 'snapshot', data: structuredClone(snapshot) };
        if (args.command.command === 'save_filter') {
          const filter = {
            id: '01FILTER',
            name: args.command.input.name,
            view: args.command.input.view,
            query: args.command.input.query,
            created_at: '2026-11-02T00:00:00Z',
          };
          snapshot.saved_filters = [filter];
          return { type: 'filter', data: filter };
        }
        return { type: 'task', data: structuredClone(task) };
      },
    );
    await user.type(screen.getByLabelText('Filter name'), 'Inbox graph');
    await user.selectOptions(screen.getByLabelText('Filter view'), 'Inbox');
    await user.type(screen.getByLabelText('Filter search'), 'graph');
    await user.click(screen.getByRole('button', { name: /Save filter/ }));
    await waitFor(() => expect(screen.getByText('Inbox graph')).toBeTruthy());
    await user.click(screen.getByRole('button', { name: 'Apply' }));
    await waitFor(() =>
      expect(
        (screen.getByLabelText('Search all tasks') as HTMLInputElement).value,
      ).toBe('graph'),
    );
    expect(screen.getByText('Out of your head. Into here.')).toBeTruthy();
    expect(mocked.invoke).toHaveBeenCalledWith('dispatch', {
      command: { command: 'snapshot', input: { search: 'graph' } },
    });
  });
});

it('enables providers through Preferences without sending anything',async()=>{
 const user=userEvent.setup();
 render(App);
 await screen.findByText(task.title);
 await user.click(screen.getByRole('button',{name:/AI Chat/}));
 await user.click(screen.getByText('Set up providers'));
 await user.click(screen.getByRole('checkbox',{name:/Codex/}));
 await user.click(screen.getByRole('checkbox',{name:/OpenCode/}));
 await user.click(screen.getByText('Save preferences'));
 expect(mocked.invoke).toHaveBeenCalledWith('dispatch',{command:{command:'save_settings',input:expect.objectContaining({providers:['codex','opencode']})}});
 expect(mocked.invoke).not.toHaveBeenCalledWith('ask_provider',expect.anything());
});
it('keeps a failed chat input and only applies a reviewed draft once',async()=>{
 snapshot.settings.providers=['codex','agy'];
 const user=userEvent.setup();
 render(App);
 await screen.findByText(task.title);
 await user.click(screen.getByRole('button',{name:/AI Chat/}));
 const input=screen.getByRole('textbox',{name:'Message'});
 await user.type(input,'Plan launch');
 mocked.invoke.mockRejectedValueOnce('CLI unavailable');
 await user.click(screen.getByText('Send'));
 await screen.findByText('CLI unavailable');
 expect((input as HTMLTextAreaElement).value).toBe('Plan launch');
 const draft={projects:[{name:'Launch',kind:'coding',tasks:['Test app']}],tasks:[]};
 mocked.invoke.mockResolvedValueOnce({message:'Review',draft});
 await user.click(screen.getByText('Send'));
 await screen.findByText('Test app');
 expect(mocked.invoke).toHaveBeenCalledWith('ask_provider',{request:{provider:'codex',conversation:JSON.stringify([{role:'You',text:'Plan launch'}])}});
 const approval={command:{command:'apply_draft',input:draft}};
 expect(mocked.invoke).not.toHaveBeenCalledWith('dispatch',approval);
 await user.click(screen.getByText('Save to Dayboard'));
 expect(mocked.invoke).toHaveBeenCalledWith('dispatch',approval);
 await screen.findByText('Saved to your workspace.');
 expect(screen.queryByText('Save to Dayboard')).toBeNull();
 await user.selectOptions(screen.getByLabelText('Chat provider'),'agy');
 expect(screen.queryByText('Plan launch')).toBeNull();
});

describe('Windows voice typing', () => {
  beforeEach(() => {
    vi.spyOn(navigator, 'userAgent', 'get').mockReturnValue('Windows NT 10.0');
    snapshot.settings.providers = ['codex'];
  });
  afterEach(() => vi.restoreAllMocks());

  it('opens consent settings before enabling the shortcut', async () => {
    const user = userEvent.setup();
    render(App);
    await user.click(await screen.findByRole('button', { name: /AI Chat/ }));
    await user.click(screen.getByLabelText('Set up voice typing'));
    await user.click(screen.getByLabelText(/Allow Windows voice typing/));
    await user.click(screen.getByText('Save preferences'));
    expect(mocked.invoke).toHaveBeenCalledWith('dispatch', {
      command: { command: 'save_settings', input: expect.objectContaining({ voice_typing: true }) },
    });
    expect(mocked.invoke).not.toHaveBeenCalledWith('start_voice_typing');
  });

  it('focuses the draft and keeps text on failure without sending', async () => {
    snapshot.settings.voice_typing = true;
    const user = userEvent.setup();
    render(App);
    await user.click(await screen.findByRole('button', { name: /AI Chat/ }));
    const input = screen.getByLabelText('Message') as HTMLTextAreaElement;
    await user.type(input, 'Keep this');
    mocked.invoke.mockRejectedValueOnce('Shortcut unavailable');
    await user.click(screen.getByLabelText('Dictate message'));
    await screen.findByText('Shortcut unavailable');
    expect(document.activeElement).toBe(input);
    expect(input.value).toBe('Keep this');
    mocked.invoke.mockResolvedValueOnce(undefined);
    await user.click(screen.getByLabelText('Dictate message'));
    await screen.findByText(/Stop with the Windows mic/);
    expect(mocked.invoke).toHaveBeenCalledWith('start_voice_typing');
    expect(mocked.invoke).not.toHaveBeenCalledWith('ask_provider', expect.anything());
  });
});

it('checks for updates only on request and lets users retry from About', async () => {
  const user = userEvent.setup();
  render(App);
  await screen.findByText(task.title);
  await user.click(screen.getByRole('button', { name: /Preferences/ }));
  await user.click(screen.getByRole('button', { name: 'About' }));
  expect(screen.getByText(`Version ${version}`, { exact: false })).toBeTruthy();
  expect(mocked.invoke).not.toHaveBeenCalledWith('check_for_updates');
  const check = screen.getByRole('button', { name: 'Check for updates' });
  mocked.invoke.mockRejectedValueOnce(new Error('offline'));
  await user.click(check);
  await screen.findByText(/Could not check/);
  mocked.invoke.mockResolvedValueOnce({ latest: version, available: false });
  await user.click(check);
  await screen.findByText('Dayboard is up to date.');
  mocked.invoke.mockResolvedValueOnce({ latest: '0.10.0', available: true });
  await user.click(check);
  await screen.findByText(/v0\.10\.0 is available/);
  mocked.invoke.mockResolvedValueOnce(undefined);
  await user.click(screen.getByRole('button', { name: /View release on GitHub/ }));
  expect(mocked.invoke).toHaveBeenLastCalledWith('open_releases');
  expect(screen.queryByText('Save preferences')).toBeNull();
});

it('offers independent times and snoozes only the selected alert',async()=>{
 snapshot.reminders=[{id:'r',title:'Leave now',at:'2026-11-02T10:00:00Z',pending:true,task_id:null}]
 const user=userEvent.setup();render(App)
 await user.click(await screen.findByRole('button',{name:/Reminders/}))
 await user.click(screen.getByText('+ Add another time'))
 expect(screen.getByLabelText('Time 2')).toBeTruthy()
 await user.click(screen.getByText('Snooze 10m'))
 expect(mocked.invoke).toHaveBeenCalledWith('dispatch',{command:{command:'reminder_action',input:{id:'r',snooze_min:10,dry_run:false}}})
})
it('shows Today departures, sends the correct Maps mode and defaults new trips to bike from Home',async()=>{
 snapshot.places=['Home','Gym'].map((name,i)=>({id:name,name,address:name,is_home:!i,notes:'',updated_at:''}))
 snapshot.today_departures=[{departure_id:'trip',origin_place_id:'Home',destination_place_id:'Gym',mode:'car',title:'Workout',date:snapshot.today,arrive_utc:'2026-11-02T18:00:00Z',leave_utc:'2026-11-02T17:43:00Z',travel_min:12,buffer_min:5}]
 const user=userEvent.setup();render(App)
 expect(await screen.findByText('Leave 17:43')).toBeTruthy()
 await user.click(screen.getByText(/Google Maps ↗/))
 expect(mocked.invoke).toHaveBeenCalledWith('open_maps_directions',{origin:'Home',destination:'Gym',mode:'car'})
 await user.click(screen.getByRole('button',{name:/Places/}))
 expect((screen.getByLabelText('From') as HTMLSelectElement).value).toBe('Home')
 expect((screen.getByLabelText('Travel by') as HTMLSelectElement).value).toBe('bicycle')
 await user.selectOptions(screen.getByLabelText('Destination'),'Gym')
 await user.type(screen.getByLabelText('Travel minutes'),'20')
 await user.click(screen.getByText('Save time'))
 expect(mocked.invoke).toHaveBeenCalledWith('dispatch',{command:{command:'set_travel_estimate',input:{origin_place_id:'Home',destination_place_id:'Gym',mode:'bicycle',duration_min:20}}})
})
it('previews reminders locally in chat without any configured provider',async()=>{
 const user=userEvent.setup();render(App);await user.click(await screen.findByRole('button',{name:/AI Chat/}))
 await user.type(screen.getByLabelText('Message'),'Remind me to leave tomorrow at 4 PM')
 mocked.invoke.mockResolvedValueOnce({type:'reminder',data:{title:'leave',at:'2026-11-03T16:00:00Z'}})
 await user.click(screen.getByText('Send'))
 await user.click(await screen.findByText('Save reminder'))
 expect(mocked.invoke).toHaveBeenCalledWith('dispatch',{command:{command:'create_reminders',input:{title:'leave',task_id:null,times:['2026-11-03T16:00']}}})
 expect(mocked.invoke.mock.calls.some(c=>c[0]==='ask_provider')).toBe(false)
})

it('shows the Home prompt before any places are saved',async()=>{
 const user=userEvent.setup();render(App)
 await user.click(await screen.findByRole('button',{name:/Places/}))
 expect(screen.getByText('Set your Home address')).toBeTruthy()
 expect((screen.getByLabelText('Default Home') as HTMLInputElement).checked).toBe(true)
})
it('switches a weekly departure to Car and offers to set a missing time',async()=>{
 snapshot.departures=[{id:'gym',title:'Workout',mode:'bicycle',origin_place_id:'A',destination_place_id:'B',arrive_time:'17:00',weekdays:31,end_time:null,buffer_min:5,active:true,remind:true,notes:''}]
 const user=userEvent.setup();render(App)
 await user.click(await screen.findByRole('button',{name:/Places/}))
 expect(screen.getByText('Set travel time')).toBeTruthy()
 await user.click(screen.getByText('Switch to Car'))
 expect(mocked.invoke).toHaveBeenCalledWith('dispatch',{command:{command:'set_departure_mode',input:{id:'gym',mode:'car'}}})
})

it('manages a private Routes key from Places without sending it to core', async () => {
  const user = userEvent.setup();
  render(App);
  await user.click(await screen.findByRole('button', { name: /Places/ }));
  mocked.invoke.mockResolvedValueOnce(false);
  await user.click(screen.getByRole('button', { name: 'Google Routes API key' }));
  const input = screen.getByLabelText('Google Routes API key') as HTMLInputElement;
  expect(input.type).toBe('password');
  mocked.invoke.mockResolvedValueOnce(undefined);
  await user.type(input, 'fixture-only{Enter}');
  expect(mocked.invoke).toHaveBeenCalledWith('set_google_routes_key', { key: 'fixture-only' });
  expect(input.value).toBe('');
  mocked.invoke.mockResolvedValueOnce(undefined);
  await user.type(input, 'replacement');
  await user.click(screen.getByRole('button', { name: 'Replace key' }));
  expect(mocked.invoke).toHaveBeenCalledWith('set_google_routes_key', { key: 'replacement' });
  mocked.invoke.mockResolvedValueOnce(undefined);
  await user.click(screen.getByRole('button', { name: 'Remove key' }));
  expect(mocked.invoke).toHaveBeenCalledWith('clear_google_routes_key', {});
  expect(screen.getByText(/No stored key/)).toBeTruthy();
  await user.click(screen.getByRole('button', { name: 'Save preferences' }));
  expect(JSON.stringify(mocked.invoke.mock.calls.filter(([name]) => name === 'dispatch'))).not.toMatch(/fixture-only|replacement/);
});
