<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import {
    dispatch,
    type Snapshot,
    type Run,
    type Place,
    type Trip,
    type Route,
    type Mode,
  } from './lib/api';
  import { localInput } from './lib/dates';
  let {
    snapshot,
    run,
    busy,
    today = false,
    manage,
    configure,
    hasKey = $bindable(false),
  }: {
    snapshot: Snapshot;
    run: Run;
    busy: boolean;
    today?: boolean;
    configure?: () => void;
    hasKey?: boolean;
    manage?: () => void;
  } = $props();
  let places = $derived(snapshot.places ?? []),
    home = $derived(places.find((x) => x.is_home));
  let name = (id: string) => places.find((p) => p.id === id)?.name;
  let stamp = (s: string) =>
    localInput(s, snapshot.settings.timezone).replace('T', ' · ');
  let days = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];
  let p = $state({ id: '', name: '', address: '', is_home: false, notes: '' });
  let d = $state<Trip>({
    id: '',
    title: '',
    origin_place_id: '',
    destination_place_id: '',
    weekdays: 31,
    arrive_time: '09:00',
    end_time: null,
    buffer_min: 5,
    mode: 'bicycle',
    active: true,
    remind: true,
    notes: '',
  });
  let origin = $derived(d.origin_place_id || home?.id || '');
  let route = $derived({
    origin_place_id: origin,
    destination_place_id: d.destination_place_id,
    mode: d.mode,
  });
  let cached = $derived(
    snapshot.travel_estimates?.find(
      (x) =>
        x.origin_place_id === origin &&
        x.destination_place_id === d.destination_place_id &&
        x.mode === d.mode,
    ),
  );
  let stale = $derived(
    cached &&
      places.some(
        (p) =>
          [origin, d.destination_place_id].includes(p.id) &&
          p.updated_at > cached!.updated_at,
      ),
  );
  let minutes = $derived.by(() => {
      const x = route;
      return x.destination_place_id ? cached?.duration_min : undefined;
    }),
    preview = $state(''),
    error = $state(''),
    loading = $state(false);
  let valid = $derived(
    Boolean(
      origin && d.destination_place_id && origin !== d.destination_place_id,
    ),
  );
  let placeForm = $state<HTMLFormElement>(),
    tripForm = $state<HTMLFormElement>();
  $effect(() => {
    if (!today && snapshot.settings.google_routes_enabled)
      void invoke<boolean>('google_routes_status')
        .then((x) => (hasKey = x))
        .catch((e) => (error = String(e)));
  });

  $effect(() => {
    preview = '';
    if (
      today ||
      !valid ||
      !cached ||
      !d.arrive_time ||
      !d.weekdays ||
      d.buffer_min == null
    )
      return;
    let active = true;
    void dispatch({
      command: 'preview_departure',
      input: {
        ...route,
        arrive_time: d.arrive_time,
        buffer_min: d.buffer_min,
        weekdays: d.weekdays,
      },
    })
      .then((r) => {
        if (active && r.type === 'departure_preview' && r.data)
          preview = stamp(r.data);
      })
      .catch((e) => {
        if (active) error = String(e);
      });
    return () => {
      active = false;
    };
  });
  async function shell(r: Route, refresh = false) {
    error = '';
    loading = true;
    try {
      await invoke(
        refresh ? 'refresh_travel_estimate' : 'open_maps_directions',
        {
          origin: r.origin_place_id,
          destination: r.destination_place_id,
          mode: r.mode,
        },
      );
    } catch (e) {
      error = String(e);
    } finally {
      loading = false;
    }
  }
  function editPlace(x?: Place) {
    p = x
      ? { ...x }
      : { id: '', name: '', address: '', notes: '', is_home: !home };
    if (x) placeForm?.scrollIntoView?.({ block: 'center' });
  }
  async function savePlace() {
    const result = await run({
      command: 'save_place',
      input: { ...p, id: p.id || null, is_home: p.is_home || !home },
    });
    if (result?.type === 'place') {
      if (!p.id && !result.data.is_home)
        d.destination_place_id = result.data.id;
      editPlace();
      p.is_home = false;
    }
  }
  function reset() {
    d = {
      id: '',
      title: '',
      origin_place_id: '',
      destination_place_id: '',
      weekdays: 31,
      arrive_time: '09:00',
      end_time: null,
      buffer_min: 5,
      mode: 'bicycle',
      active: true,
      remind: true,
      notes: '',
    };
  }
  async function saveTrip() {
    if (minutes != null && minutes !== cached?.duration_min) {
      if (
        !(await run({
          command: 'set_travel_estimate',
          input: { ...route, duration_min: minutes },
        }))
      )
        return;
    }
    if (
      await run({
        command: 'save_departure',
        input: {
          ...d,
          ...route,
          id: d.id || null,
          end_time: d.end_time || null,
        },
      })
    )
      reset();
  }
  async function remove(
    command: 'delete_place' | 'delete_departure',
    id: string,
  ) {
    if (await run({ command, input: { id, dry_run: true } }))
      pendingDelete = { command, id };
  }
  let pendingDelete = $state<{
    command: 'delete_place' | 'delete_departure';
    id: string;
  }>();
  async function confirmDelete() {
    if (!pendingDelete) return;
    const { command, id } = pendingDelete;
    if (await run({ command, input: { id, dry_run: false } })) {
      if (p.id === id) editPlace();
      if (
        d.id === id ||
        d.destination_place_id === id ||
        d.origin_place_id === id
      )
        reset();
      pendingDelete = undefined;
    }
  }
  const modeName = (m: Mode) => (m === 'car' ? 'Car' : 'Bike');
</script>

{#snippet maps(r: Route)}
  <button type="button" disabled={loading} onclick={() => shell(r)}
    >Google Maps ↗</button
  >
{/snippet}
<section class="travel">
  {#if pendingDelete}
    <div class="line confirm">
      <strong
        >Remove {name(pendingDelete.id) ??
          snapshot.departures?.find((x) => x.id === pendingDelete?.id)
            ?.title}?</strong
      >
      <button disabled={busy} onclick={confirmDelete}>Confirm removal</button
      ><button onclick={() => (pendingDelete = undefined)}>Keep</button>
    </div>
  {/if}
  {#if error}<p role="alert">{error}</p>{/if}
  {#if today}
    <h2>Leaving today</h2>
    {#each snapshot.today_departures ?? [] as x (x.departure_id + x.date)}
      <article>
        <div class="line">
          <strong>{x.title}</strong>{#if x.leave_utc}<b class="accent"
              >Leave {stamp(x.leave_utc).slice(-5)}</b
            >{:else}<button onclick={manage}>Set travel time</button>{/if}
        </div>
        <div class="line">
          {name(x.origin_place_id)} → {name(x.destination_place_id)} · {modeName(
            x.mode,
          )} · Arrive {stamp(x.arrive_utc)}
          {@render maps(x)}
        </div>
      </article>
    {/each}
  {:else}
    <header>
      <h1>Places</h1>
      <p>
        Plan weekly trips in {snapshot.settings.timezone}. Google Maps opens
        directions in your browser.
      </p>
      <button type="button" onclick={configure}>Google Routes API key</button>
      <small>{!snapshot.settings.google_routes_enabled ? 'Optional · Google Routes is off' : hasKey ? 'Key saved · Refresh available' : 'Add a key to refresh travel times'}</small>
    </header>
    <form
      bind:this={placeForm}
      onsubmit={(e) => {
        e.preventDefault();
        void savePlace();
      }}
    >
      <h2>
        {p.id ? 'Edit place' : home ? 'Add a place' : 'Set your Home address'}
      </h2>
      <div class="fields">
        <label
          >Place name<input
            required
            bind:value={p.name}
            placeholder={home ? 'Dentist' : 'Home'}
          /></label
        >
        <label>Address<input required bind:value={p.address} /></label><label
          >Place notes<input bind:value={p.notes} /></label
        >
      </div>
      <div class="line">
        <label
          ><input
            type="checkbox"
            checked={p.is_home || !home}
            disabled={!home}
            onchange={(e) => (p.is_home = e.currentTarget.checked)}
          />Default Home</label
        >
        <button class="primary" disabled={busy}>Save place</button
        >{#if p.id}<button type="button" onclick={() => editPlace()}
            >Cancel</button
          >{/if}
      </div>
    </form>
    {#each places as x (x.id)}
      <div class="line">
        <strong>{x.is_home ? '⌂ ' : ''}{x.name}</strong><small
          >{x.address}</small
        ><button onclick={() => editPlace(x)}>Edit</button><button
          disabled={busy}
          onclick={() => remove('delete_place', x.id)}>Delete</button
        >
      </div>
    {/each}
    {#if places.length >= 2}
      <form
        bind:this={tripForm}
        onsubmit={(e) => {
          e.preventDefault();
          void saveTrip();
        }}
      >
        <h2>{d.id ? 'Edit departure' : 'New departure'}</h2>
        <div class="fields">
          <label
            >From<select
              value={origin}
              onchange={(e) => (d.origin_place_id = e.currentTarget.value)}
              >{#each places as x (x.id)}<option value={x.id}>{x.name}</option
                >{/each}</select
            ></label
          >
          <label
            >Destination<select required bind:value={d.destination_place_id}
              ><option value="">Choose a place</option
              >{#each places as x (x.id)}<option
                  disabled={x.id === origin}
                  value={x.id}>{x.name}</option
                >{/each}</select
            ></label
          >
          <label
            >Travel by<select bind:value={d.mode}
              ><option value="bicycle">Bike</option><option value="car"
                >Car</option
              ></select
            ></label
          >
        </div>
        {#if valid}
          <div class="line">
            <label
              >Travel minutes<input
                type="number"
                min="1"
                max="1440"
                bind:value={minutes}
              /></label
            >
            <button
              type="button"
              disabled={busy || !minutes}
              onclick={() =>
                run({
                  command: 'set_travel_estimate',
                  input: { ...route, duration_min: minutes! },
                })}>Save time</button
            >
            {#if snapshot.settings.google_routes_enabled}<button
                type="button"
                disabled={!hasKey || loading}
                onclick={() => shell(route, true)}
                >{loading ? 'Refreshing…' : 'Refresh time'}</button
              >{/if}
            {@render maps(route)}
          </div>
          <small
            >{cached
              ? cached.duration_min +
                ' min · ' +
                cached.traffic +
                ' · ' +
                stamp(cached.updated_at)
              : 'Set travel time to enable leave reminders.'}{stale
              ? ' · Place changed — check this time.'
              : ''}</small
          >
        {/if}
        <div class="fields">
          <label>Trip title<input required bind:value={d.title} /></label><label
            >Be there by<input
              required
              type="time"
              bind:value={d.arrive_time}
            /></label
          >
          <label
            >End (optional)<input type="time" bind:value={d.end_time} /></label
          >
          <label
            >Buffer minutes<input
              required
              type="number"
              min="0"
              max="240"
              bind:value={d.buffer_min}
            /></label
          >
        </div>
        <div class="line">
          {#each days as day, i (day)}<button
              type="button"
              aria-pressed={!!(d.weekdays & (1 << i))}
              onclick={() => (d.weekdays ^= 1 << i)}>{day}</button
            >{/each}
        </div>
        <label>Trip notes<input bind:value={d.notes} /></label>
        <div class="line">
          <label
            ><input type="checkbox" bind:checked={d.remind} />Remind me to leave</label
          ><label><input type="checkbox" bind:checked={d.active} />Active</label
          >
          {#if preview}<strong class="accent">Leave {preview}</strong>{/if}
        </div>
        <div class="line">
          <button class="primary" disabled={busy || !valid || !d.weekdays}
            >Save departure</button
          >{#if d.id}<button type="button" onclick={reset}>Cancel edit</button
            >{/if}
        </div>
      </form>
    {:else}<p>Add Home and a destination to plan your first departure.</p>{/if}
    <h2>Weekly departures</h2>
    {#each snapshot.departures ?? [] as trip (trip.id)}
      {@const next = snapshot.upcoming_departures?.find(
        (x) => x.departure_id === trip.id,
      )}
      <article>
        <div class="line">
          <strong>{trip.title} {trip.active ? '' : '· Paused'}</strong>{days
            .filter((_, i) => trip.weekdays & (1 << i))
            .join(' ')} · {trip.arrive_time}
        </div>
        <div>
          {name(trip.origin_place_id)} → {name(trip.destination_place_id)} · {modeName(
            trip.mode,
          )} · {trip.buffer_min} min buffer
        </div>
        {#if trip.active}<b class="accent"
            >{next?.leave_utc
              ? 'Leave ' + stamp(next.leave_utc)
              : 'Set travel time'}</b
          >{/if}
        <div class="line">
          <button
            disabled={busy}
            onclick={() =>
              run({
                command: 'set_departure_mode',
                input: {
                  id: trip.id,
                  mode: trip.mode === 'car' ? 'bicycle' : 'car',
                },
              })}>Switch to {trip.mode === 'car' ? 'Bike' : 'Car'}</button
          >
          {@render maps(trip)}<button
            onclick={() => {
              d = { ...trip };
              tripForm?.scrollIntoView?.({ block: 'center' });
            }}>Edit trip</button
          ><button
            disabled={busy}
            onclick={() => remove('delete_departure', trip.id)}>Delete</button
          >
        </div>
      </article>
    {/each}
  {/if}
</section>

<style>
  .confirm {
    position: fixed;
    bottom: 18px;
    left: 50%;
    transform: translateX(-50%);
    background: var(--surface);
    border: 1px solid var(--border);
    padding: 14px;
    z-index: 10;
    border-radius: 12px;
  }
</style>
