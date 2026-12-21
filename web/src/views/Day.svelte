<script lang="ts">
  // The day on a phone (pages/PhoneShell, which has its date and hours in the header). On a
  // computer the same pieces are in the Desk's side panel (components/DeskPanel).
  import DayList from '../components/DayList.svelte';
  import DeskNotes from '../components/DeskNotes.svelte';
  import InboxCard from '../components/InboxCard.svelte';
  import LogWork from '../components/LogWork.svelte';
  import NeedsYou from '../components/NeedsYou.svelte';
  import WhereWasI from '../components/WhereWasI.svelte';
  import WrapUp from '../components/WrapUp.svelte';
</script>

<div class="day">
  <WhereWasI />
  <article class="paper log"><LogWork plain /></article>
  <DayList />
  <WrapUp />
  <NeedsYou />
  <DeskNotes />
  <InboxCard />
</div>

<style>
  .day {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .log {
    padding: 12px;
  }
</style>
