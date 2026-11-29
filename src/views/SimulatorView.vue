<script setup lang="ts">
import { computed, onMounted } from "vue";
import {
  executeErrorMessage,
  executeSimulatorCleanup,
  executing,
  goTo,
  logError,
  selectedSimulators,
  settings,
  simulatorAcknowledged,
  simulatorError,
  simulatorLastResult,
  simulatorPlan,
  simulatorResultSummary,
  simulatorSample,
  simulatorScanning,
  simulatorSelectedSummary,
  simulatorSnapshot,
  startSimulatorScan,
  toggleSimulator
} from "../state";
import SafetyBadge from "../components/SafetyBadge.vue";
import ReasonList from "../components/ReasonList.vue";
import RevealPathButton from "../components/RevealPathButton.vue";
import StatCard from "../components/StatCard.vue";
import {
  compareSizeNullsLast,
  detailText,
  formatBytes,
  formatCount,
  formatRelTime,
  warningText
} from "../format";
import { messages } from "../i18n";
import { isDesktop } from "../platform";

const desktop = isDesktop();
const records = computed(() => simulatorSnapshot.value?.records ?? []);
const supported = computed(() => simulatorSnapshot.value?.supported !== false);
const sortedResults = computed(() =>
  [...simulatorLastResult.value].sort(
    (a, b) => compareSizeNullsLast(a.size_bytes, b.size_bytes) || a.target.localeCompare(b.target)
  )
);
const visibleRecords = computed(() => {
  const minBytes = settings.min_artifact_mb * 1024 * 1024;
  return records.value
    .filter(
      (record) =>
        record.size_bytes === null ||
        record.size_bytes >= minBytes ||
        record.safety.status === "Unsafe"
    )
    .sort(
      (a, b) =>
        compareSizeNullsLast(a.size_bytes, b.size_bytes) ||
        a.kind.localeCompare(b.kind) ||
        a.name.localeCompare(b.name)
    );
});
const selected = computed(() =>
  records.value.filter((record) => selectedSimulators.value.includes(record.identifier))
);
const runtimeCount = computed(() => records.value.filter((record) => record.kind === "runtime").length);
const deviceCount = computed(() => records.value.filter((record) => record.kind === "device").length);
const totalBytes = computed(() =>
  visibleRecords.value.reduce((sum, record) => sum + (record.size_bytes ?? 0), 0)
);
const totalUnknown = computed(
  () => visibleRecords.value.filter((record) => record.size_bytes === null).length
);
const canRun = computed(
  () =>
    desktop &&
    supported.value &&
    !simulatorScanning.value &&
    !executing.value &&
    simulatorPlan.value.deletions.length > 0 &&
    simulatorPlan.value.blockers.length === 0 &&
    simulatorAcknowledged.value
);

onMounted(() => {
  if (!simulatorSnapshot.value) void startSimulatorScan();
});

function scan() {
  void startSimulatorScan();
}
</script>

<template>
  <div class="stack page--wide">
    <div class="spread">
      <div>
        <h1>{{ messages.simulators.title }}</h1>
        <p class="faint tiny">{{ messages.simulators.lede }}</p>
      </div>
      <div class="row-wrap">
        <span v-if="simulatorSample" class="badge badge--accent">{{ messages.app.sampleData }}</span>
        <button class="btn" :disabled="simulatorScanning || executing" @click="scan">
          {{ simulatorScanning ? messages.simulators.scanning : messages.simulators.rescan }}
        </button>
      </div>
    </div>

    <p class="rules-summary"><strong>{{ messages.rules.shortLabel }}</strong>{{ messages.simulators.rulesSummary }}</p>

    <div v-if="!desktop" class="notice">{{ messages.preview.notice }}</div>
    <div v-if="!supported" class="notice">{{ messages.simulators.unsupported }}</div>
    <div v-if="simulatorError" class="notice notice--unsafe">{{ messages.simulators.scanFailed }}</div>
    <div v-if="executeErrorMessage" class="notice notice--unsafe">{{ executeErrorMessage }}</div>
    <p v-if="logError" class="notice notice--unsafe">{{ messages.errors.logWrite(logError) }}</p>

    <div class="stat-grid stat-grid--4">
      <StatCard
        :label="messages.simulators.stats.runtimes"
        :value="String(runtimeCount)"
        :sub="messages.simulators.stats.runtimesSub"
      />
      <StatCard
        :label="messages.simulators.stats.devices"
        :value="String(deviceCount)"
        :sub="messages.simulators.stats.devicesSub"
      />
      <StatCard
        :label="messages.simulators.stats.bytes"
        tone="accent"
        :value="formatBytes(totalBytes, { approximate: totalUnknown > 0 })"
        :sub="totalUnknown > 0 ? messages.simulators.stats.bytesUnknown(totalUnknown) : messages.simulators.stats.bytesSub"
      />
      <StatCard
        :label="messages.simulators.stats.selected"
        tone="safe"
        value-tone
        :value="String(simulatorSelectedSummary.count)"
        :sub="messages.simulators.stats.selectedSub(formatBytes(simulatorSelectedSummary.bytes, { approximate: simulatorSelectedSummary.unknown > 0 }))"
      />
    </div>

    <div v-for="warning in simulatorSnapshot?.warnings || []" :key="warning" class="banner banner--warn">
      <span>⚠</span>
      <span>{{ warningText(warning) }}</span>
    </div>

    <div class="card">
      <div class="card__head">
        <h2>{{ messages.simulators.inventoryTitle }}</h2>
        <span class="faint tiny">{{ messages.simulators.inventoryHint }}</span>
      </div>
      <div class="card__body card__body--flush">
        <div v-for="record in visibleRecords" :key="`${record.kind}-${record.identifier}`" class="item-row">
          <div class="item-row__check">
            <input
              class="check"
              type="checkbox"
              :checked="selectedSimulators.includes(record.identifier)"
              :disabled="record.safety.status === 'Unsafe' || executing"
              :title="record.safety.status === 'Unsafe' ? messages.common.unsafeTooltip : ''"
              @change="toggleSimulator(record.identifier)"
            />
          </div>
          <div class="item-row__main">
            <div class="item-row__head">
              <span class="chip">
                {{ record.kind === "runtime" ? messages.simulators.runtime : messages.simulators.device }}
              </span>
              <span class="item-row__name" :title="record.path">{{ record.name }}</span>
              <span class="chip">{{ record.platform }} {{ record.version }}</span>
              <span class="chip">{{ record.state }}</span>
            </div>
            <div class="item-row__meta">
              <span>{{ record.identifier }}</span>
              <span>·</span>
              <span v-if="record.kind === 'runtime'">
                {{ messages.simulators.devices(formatCount(record.associated_devices)) }}
              </span>
              <span v-else>{{ record.state }}</span>
              <span>·</span>
              <span>{{ formatRelTime(record.last_used_at) }}</span>
            </div>
            <div class="item-row__foot">
              <div class="item-row__reasons">
                <ReasonList :reasons="record.safety.reasons" />
              </div>
              <RevealPathButton v-if="record.path" :path="record.path" />
            </div>
          </div>
          <div class="item-row__figures">
            <span class="item-row__size">{{ formatBytes(record.size_bytes) }}</span>
            <SafetyBadge :status="record.safety.status" />
          </div>
        </div>

        <div v-if="visibleRecords.length === 0" class="empty">
          {{ messages.simulators.empty }}
        </div>
      </div>
    </div>

    <div v-if="simulatorPlan.deletions.length > 0 || simulatorPlan.blockers.length > 0" class="card">
      <div class="card__head">
        <h2>{{ messages.simulators.planTitle }}</h2>
        <span class="faint tiny">{{ messages.simulators.planHint }}</span>
      </div>
      <div class="card__body">
        <p class="faint tiny">{{ messages.simulators.planLede }}</p>
        <p v-if="selected.length === 0" class="faint">{{ messages.simulators.noSelection }}</p>
        <div v-for="item in simulatorPlan.deletions" :key="item.identifier" class="row-wrap" style="padding: 6px 0">
          <span class="chip">{{ item.kind }}</span>
          <span class="mono">{{ item.name }} · {{ item.identifier }}</span>
          <span class="numeric faint">{{ formatBytes(item.size_bytes) }}</span>
        </div>
        <p class="faint tiny">
          {{ messages.simulators.planTotal(formatBytes(simulatorPlan.total_bytes, { approximate: simulatorPlan.total_bytes_unknown > 0 })) }}
        </p>
        <div v-for="blocker in simulatorPlan.blockers" :key="blocker" class="banner banner--danger">
          <span>✕</span><span>{{ blocker }}</span>
        </div>
        <div class="banner banner--warn">
          <span>⚠</span><span>{{ messages.simulators.permanentWarning }}</span>
        </div>
        <label class="confirm" style="padding-top: 8px">
          <input v-model="simulatorAcknowledged" class="check check--confirm" type="checkbox" :disabled="executing" />
          <span class="confirm__body">
            <span class="confirm__eyebrow">{{ simulatorAcknowledged ? messages.plan.confirmed : messages.plan.confirmRequired }}</span>
            <span class="confirm__text">{{ messages.simulators.ackConfirm }}</span>
            <span v-if="!simulatorAcknowledged" class="confirm__hint">{{ messages.plan.confirmHint }}</span>
          </span>
        </label>
        <div class="actionbar__side" style="justify-content: flex-end; padding-top: 8px">
          <button class="btn btn--danger" :disabled="!canRun" @click="executeSimulatorCleanup">
            {{ executing ? messages.simulators.running : messages.simulators.execute }}
          </button>
        </div>
      </div>
    </div>

    <div v-if="simulatorLastResult.length > 0" class="card">
      <div class="card__head">
        <h2>{{ messages.simulators.resultTitle }}</h2>
      </div>
      <div class="card__body">
        <p class="muted">
          {{ messages.simulators.resultSummary(simulatorResultSummary.deleted, formatBytes(simulatorResultSummary.bytes, { approximate: simulatorResultSummary.unknown > 0 }), simulatorResultSummary.failed) }}
        </p>
        <table class="table">
          <thead>
            <tr>
              <th class="cell-target">{{ messages.simulators.columns.target }}</th>
              <th class="cell-detail">{{ messages.simulators.columns.detail }}</th>
              <th class="cell-outcome">{{ messages.simulators.columns.result }}</th>
              <th class="cell-size cell-bytes">{{ messages.simulators.columns.size }}</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="(item, index) in sortedResults" :key="`${item.target}-${index}`">
              <td class="cell-target"><div class="row-wrap"><span class="mono">{{ item.target }}</span></div></td>
              <td class="cell-detail tiny faint">{{ detailText(item.detail_code, item.detail_args, item.detail) }}</td>
              <td class="cell-outcome"><span class="outcome" :class="`outcome--${item.result}`">{{ messages.common.outcome[item.result] }}</span></td>
              <td class="cell-size cell-bytes numeric">{{ formatBytes(item.size_bytes) }}</td>
            </tr>
          </tbody>
        </table>
      </div>
    </div>

    <div class="actionbar">
      <div class="actionbar__side">
        <button class="btn" @click="goTo('history')">{{ messages.simulators.history }}</button>
      </div>
      <span class="actionbar__summary faint tiny">{{ messages.simulators.footer }}</span>
      <div class="actionbar__side" style="margin-left: auto">
        <button class="btn" @click="goTo('welcome')">{{ messages.simulators.backToProject }}</button>
      </div>
    </div>
  </div>
</template>
