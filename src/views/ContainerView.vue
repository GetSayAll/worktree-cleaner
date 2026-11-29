<script setup lang="ts">
import { computed, onMounted } from "vue";
import {
  containerAcknowledged,
  containerError,
  containerLastResult,
  containerPlan,
  containerResultSummary,
  containerSample,
  containerScanning,
  containerSnapshot,
  executeContainerCleanup,
  executeErrorMessage,
  executing,
  goTo,
  logError,
  selectedContainers,
  startContainerScan,
  toggleContainer,
  toggleGroupContainers
} from "../state";
import ReasonList from "../components/ReasonList.vue";
import SafetyBadge from "../components/SafetyBadge.vue";
import StatCard from "../components/StatCard.vue";
import { detailText, warningText } from "../format";
import { messages } from "../i18n";
import { isDesktop } from "../platform";

const desktop = isDesktop();
const rows = computed(() => containerSnapshot.value?.rows ?? []);
const containers = computed(() => containerSnapshot.value?.containers ?? []);
const available = computed(() => containerSnapshot.value?.available !== false);
const activeTotal = computed(() => rows.value.reduce((sum, row) => sum + (row.active ?? 0), 0));
const reclaimableRows = computed(
  () => rows.value.filter((row) => row.reclaimable.trim().length > 0).length
);
const selectableContainers = computed(() =>
  containers.value
    .filter((record) => isStopped(record.state) && record.safety.status !== "Unsafe")
    .map((record) => record.id)
);
const allStoppedSelected = computed(
  () =>
    selectableContainers.value.length > 0 &&
    selectableContainers.value.every((id) => selectedContainers.value.includes(id))
);
const selected = computed(() =>
  containers.value.filter((record) => selectedContainers.value.includes(record.id))
);
const hasPlan = computed(
  () => containerPlan.value.deletions.length > 0 || containerPlan.value.blockers.length > 0
);
const canRun = computed(
  () =>
    desktop &&
    !containerScanning.value &&
    !executing.value &&
    containerPlan.value.deletions.length > 0 &&
    containerPlan.value.blockers.length === 0 &&
    containerAcknowledged.value
);

onMounted(() => {
  if (!containerSnapshot.value) void startContainerScan();
});

function isStopped(state: string): boolean {
  return ["exited", "created", "dead"].includes(state.toLowerCase());
}
</script>

<template>
  <div class="stack page--wide">
    <div class="spread">
      <div>
        <h1>{{ messages.containers.title }}</h1>
        <p class="faint tiny">{{ messages.containers.lede }}</p>
      </div>
      <div class="row-wrap">
        <span v-if="containerSample" class="badge badge--accent">{{ messages.app.sampleData }}</span>
        <button class="btn" :disabled="containerScanning || executing" @click="startContainerScan">
          {{ containerScanning ? messages.containers.scanning : messages.containers.rescan }}
        </button>
      </div>
    </div>

    <p class="rules-summary">
      <strong>{{ messages.rules.shortLabel }}</strong>{{ messages.containers.rulesSummary }}
    </p>

    <div v-if="!desktop" class="notice">{{ messages.preview.notice }}</div>
    <div v-if="containerError" class="notice notice--unsafe">{{ messages.containers.scanFailed }}</div>
    <div v-if="!available" class="notice notice--warn">{{ messages.containers.unavailable }}</div>
    <div v-if="executeErrorMessage" class="notice notice--unsafe">{{ executeErrorMessage }}</div>
    <p v-if="logError" class="notice notice--unsafe">{{ messages.errors.logWrite(logError) }}</p>

    <div class="stat-grid">
      <StatCard
        :label="messages.containers.stats.kinds"
        :value="String(rows.length)"
        :sub="messages.containers.stats.kindsSub"
      />
      <StatCard
        :label="messages.containers.stats.active"
        tone="accent"
        :value="String(activeTotal)"
        :sub="messages.containers.stats.activeSub"
      />
      <StatCard
        :label="messages.containers.stats.reclaimable"
        :value="String(reclaimableRows)"
        :sub="messages.containers.stats.reclaimableSub"
      />
    </div>

    <div v-for="warning in containerSnapshot?.warnings || []" :key="warning" class="banner banner--warn">
      <span>⚠</span>
      <span>{{ warningText(warning) }}</span>
    </div>

    <div class="card">
      <div class="card__head">
        <h2>{{ messages.containers.inventoryTitle }}</h2>
        <span class="faint tiny">{{ messages.containers.inventoryHint }}</span>
      </div>
      <div class="card__body card__body--flush">
        <table class="table table--containers">
          <thead>
            <tr>
              <th class="cell-target">{{ messages.containers.columns.kind }}</th>
              <th class="cell-detail">{{ messages.containers.columns.active }}</th>
              <th class="cell-detail">{{ messages.containers.columns.count }}</th>
              <th class="cell-size cell-bytes">{{ messages.containers.columns.size }}</th>
              <th class="cell-metric">{{ messages.containers.columns.reclaimable }}</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="row in rows" :key="row.kind">
              <td class="cell-target">{{ row.kind }}</td>
              <td class="cell-detail">{{ row.active ?? messages.common.unknown }}</td>
              <td class="cell-detail">{{ row.total_count }}</td>
              <td class="cell-size cell-bytes numeric">{{ row.size }}</td>
              <td class="cell-metric numeric">{{ row.reclaimable }}</td>
            </tr>
          </tbody>
        </table>
        <div v-if="rows.length === 0" class="empty">{{ messages.containers.empty }}</div>
      </div>
    </div>

    <div class="card">
      <div class="card__head">
        <h2>{{ messages.containers.containersTitle }}</h2>
        <span class="faint tiny">{{ messages.containers.containersHint }}</span>
      </div>
      <div class="card__body card__body--flush">
        <div class="select-all">
          <input
            class="check"
            type="checkbox"
            :checked="allStoppedSelected"
            :disabled="selectableContainers.length === 0 || executing"
            @change="toggleGroupContainers(selectableContainers, !allStoppedSelected)"
          />
          <span>{{ messages.containers.selectAll }}</span>
        </div>

        <div v-for="record in containers" :key="record.id" class="item-row">
          <div class="item-row__check">
            <input
              class="check"
              type="checkbox"
              :checked="selectedContainers.includes(record.id)"
              :disabled="!isStopped(record.state) || record.safety.status === 'Unsafe' || executing"
              :title="record.safety.status === 'Unsafe' ? messages.common.unsafeTooltip : ''"
              @change="toggleContainer(record.id)"
            />
          </div>
          <div class="item-row__main">
            <div class="item-row__head">
              <span class="chip">{{ record.state }}</span>
              <span class="item-row__name" :title="record.id">{{ record.name }}</span>
              <span class="chip">{{ record.image }}</span>
            </div>
            <div class="item-row__meta">
              <span class="mono">{{ record.id }}</span>
              <span>·</span>
              <span>{{ record.status }}</span>
              <span>·</span>
              <span>{{ record.created_at }}</span>
            </div>
            <div class="item-row__foot">
              <div class="item-row__reasons">
                <ReasonList :reasons="record.safety.reasons" />
              </div>
            </div>
          </div>
          <div class="item-row__figures">
            <SafetyBadge :status="record.safety.status" />
          </div>
        </div>
        <div v-if="containers.length === 0" class="empty">{{ messages.containers.emptyContainers }}</div>
      </div>
    </div>

    <div v-if="hasPlan" class="card">
      <div class="card__head">
        <h2>{{ messages.containers.planTitle }}</h2>
        <span class="faint tiny">{{ messages.containers.planHint }}</span>
      </div>
      <div class="card__body">
        <p class="faint tiny">{{ messages.containers.planLede }}</p>
        <p v-if="selected.length === 0" class="faint">{{ messages.containers.noSelection }}</p>
        <div v-for="item in containerPlan.deletions" :key="item.id" class="row-wrap" style="padding: 6px 0">
          <span class="chip">{{ item.state }}</span>
          <span class="mono">{{ item.name }} · {{ item.id }}</span>
        </div>
        <div v-for="blocker in containerPlan.blockers" :key="blocker" class="banner banner--danger">
          <span>✕</span><span>{{ blocker }}</span>
        </div>
        <label class="confirm" style="padding-top: 8px">
          <input
            v-model="containerAcknowledged"
            class="check check--confirm"
            type="checkbox"
            :disabled="executing"
          />
          <span class="confirm__body">
            <span class="confirm__eyebrow">
              {{ containerAcknowledged ? messages.plan.confirmed : messages.plan.confirmRequired }}
            </span>
            <span class="confirm__text">{{ messages.containers.ackConfirm }}</span>
            <span v-if="!containerAcknowledged" class="confirm__hint">{{ messages.plan.confirmHint }}</span>
          </span>
        </label>
        <div class="actionbar__side" style="justify-content: flex-end; padding-top: 8px">
          <button class="btn btn--danger" :disabled="!canRun" @click="executeContainerCleanup">
            {{ executing ? messages.containers.running : messages.containers.execute }}
          </button>
        </div>
      </div>
    </div>

    <div v-if="containerLastResult.length > 0" class="card">
      <div class="card__head">
        <h2>{{ messages.containers.resultTitle }}</h2>
      </div>
      <div class="card__body">
        <p class="muted">
          {{ messages.containers.resultSummary(containerResultSummary.removed, containerResultSummary.failed) }}
        </p>
        <table class="table">
          <thead>
            <tr>
              <th class="cell-target">{{ messages.containers.containerColumns.target }}</th>
              <th class="cell-detail">{{ messages.containers.containerColumns.detail }}</th>
              <th class="cell-outcome">{{ messages.containers.containerColumns.result }}</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="(item, index) in containerLastResult" :key="`${item.target}-${index}`">
              <td class="cell-target"><div class="row-wrap"><span class="mono">{{ item.target }}</span></div></td>
              <td class="cell-detail tiny faint">{{ detailText(item.detail_code, item.detail_args, item.detail) }}</td>
              <td class="cell-outcome"><span class="outcome" :class="`outcome--${item.result}`">{{ messages.common.outcome[item.result] }}</span></td>
            </tr>
          </tbody>
        </table>
      </div>
    </div>

    <div class="actionbar">
      <span class="actionbar__summary faint tiny">{{ messages.containers.footer }}</span>
      <div class="actionbar__side" style="margin-left: auto">
        <button class="btn" @click="goTo('welcome')">{{ messages.containers.backToProject }}</button>
      </div>
    </div>
  </div>
</template>
