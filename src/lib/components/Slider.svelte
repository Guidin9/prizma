<script lang="ts">
  interface Props {
    label: string;
    value: number;
    min: number;
    max: number;
    step: number;
    show?: string;
    onchange: (v: number) => void;
  }
  let { label, value, min, max, step, show = '', onchange }: Props = $props();
</script>

<label>
  <span>{label}{#if show}<em>{show}</em>{/if}</span>
  <!-- the filled part ends at the middle of the 26 px thumb -->
  <input type="range" {min} {max} {step} {value} style:--v="calc(13px + (100% - 26px) * {(value - min) / (max - min)})" oninput={(e) => onchange(+e.currentTarget.value)} />
</label>

<style>
  label { display: grid; gap: 5px; min-width: 0; }
  span { display: flex; justify-content: space-between; gap: 10px; font-size: 14px; color: var(--ink-2); white-space: nowrap; }
  em { font-style: normal; font-weight: 600; color: var(--ink); font-variant-numeric: tabular-nums; }
</style>
