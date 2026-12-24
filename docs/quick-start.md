# Dayboard quick-start guide

## First setup

1. Open the Dayboard desktop app. If you're running it from this repo, use `npm run desktop`. See the [README](../README.md#run-your-own-copy) for installation and prerequisites.
2. Open **Preferences**, click **Use this device’s timezone**, set your daily task and minute caps and work hours, then click **Save preferences**.
3. In **What’s on your mind?**, type `Review lecture notes #college p2 30m` and press **Enter**. The task lands in **Inbox** with a tag, priority, and time estimate.

## Today

Use this tab to decide what fits today and check off work as you finish it.

1. Check **Today’s capacity** for planned minutes, available minutes, and the task count. If you have classes or events on your academic schedule, **Today’s schedule** shows today’s blocks and the capacity card accounts for that time.
2. Click **Suggest a plan** and choose **Add to today** next to any task you want to take on.
3. Click the circle next to a task to complete it, or click its title to edit it.

Academic terms, recurring classes, and exceptions are managed through the optional local bridge. The desktop sidebar has no calendar setup tab. [Bridge setup](../README.md#jarvis-bridge-optional-off-by-default)

## Inbox

Use this tab to sort tasks that haven’t been assigned a planned day.

1. Capture a task without a date and find it in **Inbox**.
2. Click **Today ↗** to put it on today’s list. To plan it for another date, click its title, set **Planned day**, and click **Save changes**.
3. Open **Task details** to add notes, adjust the estimate, or set **Due** and **Repeats**. **Due** is the deadline. **Planned day** is when you intend to work on it.

## Planner

Use this tab to see the next seven days and give tasks a time slot.

1. Pick a date from the strip at the top. To place a task on that date, set its **Planned day** in **Task details**.
2. Drag the task onto an hour in the **Timeline**, or set **Time block** in **Task details** and click **Save changes**. The block lasts for the task’s estimated duration.
3. To reschedule, drag the task to another hour on that day, or edit the date and time in **Task details**.

## Projects

Use this tab to group work, track goals, and reuse common task setups.

- **Projects** — Enter a name and kind, then click **Add project**. Open a task, choose the project in **Task details**, and save. Select the project card to see **Backlog**, **Doing**, and **Done**. Change a task’s **Status** to move it between columns. A local repo path adds an **Open in VS Code** button.
- **GitHub issues** — Paste an issue URL and click **Import issue**. Dayboard creates an Inbox task from the URL.
- **Goals** — Add a goal, then link tasks using the **Goal** field in **Task details**. The goal’s progress counts completed linked tasks.
- **Templates** — Open a task and click **Save as template**. In **Projects → Templates**, click **Create task** to make a new Inbox task from it.
- **Saved filters** — Enter a name, choose a view, and optionally enter search text. Click **Save filter**, then use **Apply** to reopen that view with the saved search.

## Study

Use this tab for data structures and algorithms (DSA) practice, syllabus progress, and study deadlines.

1. Under **DSA problems**, enter a title and topic, choose a difficulty, and click **Add problem**. After solving it, choose **Review confidence** from 1 to 5 and click **Log solved** to schedule a revision. Use **Review** to log later attempts and **Topic coverage** to see progress by topic.
2. Under **Subjects**, enter a name and click **Add subject**. Select its card, add syllabus topics with **Add item**, and check them off as you finish.
3. In the subject’s **Deadlines** section, enter a title, due date, and study minutes, then click **Add deadline**. Dayboard creates study tasks before the deadline. Check **Planner** for the upcoming ones.

## Insights

Use this tab to log time and habits, review the week, and manage your data.

- **Focus** — Pick a task if you want to track time against it. Set the minutes, choose **Focus** or **Break**, and click **Start focus**. Click **Stop** when done. A stopped focus session adds elapsed minutes to its linked task.
- **Habits** — Enter a name and how often it repeats in days, then click **Add habit**. Use **Log today** when it’s due and check the current and best streaks on the habit row.
- **Last 7 days** — Review tasks created, completed, and carried over, plus focus time and estimate accuracy.
- **End-of-day review** — Write a short note about the day and click **Save review**.
- **Data** — Click **Export JSON** for a file you can import later or **Export Markdown** for a readable copy. To import, paste the path to a Dayboard JSON export and click **Import JSON**. Existing IDs are skipped.

## Completed

Use this tab to find finished and dropped tasks.

1. Use **Search tasks** and click **Find** to look up a task. Click **Clear** to return to the tab’s list.
2. Click the checkmark beside a completed task to reopen it. Click the title if you want to inspect or edit its details.

## Shortcuts

| Shortcut | Action |
| --- | --- |
| **Ctrl/Cmd + K** | Open the navigation palette |
| **Ctrl/Cmd + Shift + Space** | Open quick capture from another app |
| **N** or **/** | Focus capture or search, respectively |
| **J** or **K** | Select the next or previous task |
| **X** or **E** | Complete or reopen the selected task, or open its editor, respectively |
| **Esc** | Close the current dialog |

Try one full pass with your sample task. Move it from **Inbox** to **Today**, give it a time in **Planner**, then complete it and find it in **Completed**.
