<script setup lang="ts">
import { get_docker_container_summarys } from "@/api/docker";
import { get_all_wan_links } from "@/api/services/wan_link";
import { get_tun_link } from "@/api/apps";
import type { AppTunLink } from "@/api/apps";
import type {
  ApiFlowTarget as FlowTarget,
  ApiWeightedFlowTarget as WeightedFlowTarget,
} from "@landscape-router/types/api/schemas";
import {
  APP_TUN_LINK_LABEL,
  set_app_tun_link_id,
  wan_link_options,
} from "@/lib/wan/wan_link";
import type { WanLink } from "@/lib/wan/wan_link";
import { computed, onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";

const { t } = useI18n();

const target_rules = defineModel<WeightedFlowTarget[]>("target_rules", {
  required: true,
});

const wan_links = ref<WanLink[]>([]);
const docker_containers = ref<any[]>([]);
// 应用自带的出口网卡（mihomo TUN）：网卡在、开关开着才出现。
const tun_link = ref<AppTunLink | null>(null);

onMounted(async () => {
  wan_links.value = await get_all_wan_links();
  docker_containers.value = await get_docker_container_summarys();
  try {
    const link = await get_tun_link("mihomo");
    if (link.available && link.id) {
      tun_link.value = link;
      set_app_tun_link_id(link.id);
    }
  } catch {
    // 应用没装或没开 TUN 时这个接口也可能拿不到，不显示就是了。
  }
});

const wan_link_opts = computed(() => {
  const options = wan_link_options(wan_links.value);
  if (tun_link.value) {
    options.push({
      label: `${APP_TUN_LINK_LABEL} (${tun_link.value.iface})`,
      value: tun_link.value.id,
    });
  }
  return options;
});

const docker_options = computed(() =>
  docker_containers.value.map((e) => {
    let name = e.Names[0] ?? "";
    if (name.startsWith("/")) {
      name = name.slice(1);
    }
    return {
      label: name,
      value: name,
    };
  }),
);

enum FlowTargetEnum {
  Interface = "interface",
  NetNS = "netns",
}

function onCreate(): WeightedFlowTarget {
  return {
    target: {
      t: "interface",
      link_id: wan_link_opts.value[0]?.value ?? "",
    },
    weight: 1,
  };
}

function target_type_option(): any[] {
  return [
    {
      label: t("flow.target_rule.type_wan"),
      value: "interface",
    },
    {
      label: t("flow.target_rule.type_docker"),
      value: "netns",
    },
  ];
}

function handleUpdateValue(value: FlowTarget["t"], index: number) {
  const weight = target_rules.value[index]?.weight ?? 1;
  if (value == FlowTargetEnum.Interface) {
    target_rules.value[index] = {
      target: {
        t: FlowTargetEnum.Interface,
        link_id: wan_link_opts.value[0]?.value ?? "",
      },
      weight,
    };
  } else {
    target_rules.value[index] = {
      target: {
        t: FlowTargetEnum.NetNS,
        container_name: "",
      },
      weight,
    };
  }
}
</script>

<template>
  <!-- {{ docker_options }} -->
  <!-- {{ docker_containers }} -->
  <n-dynamic-input
    :min="0"
    :max="16"
    v-model:value="target_rules"
    :on-create="onCreate"
  >
    <template #create-button-default>
      {{ t("flow.target_rule.add_target_rule") }}
    </template>
    <template #default="{ value, index }">
      <n-input-group>
        <n-select
          :style="{ width: '24%' }"
          v-model:value="value.target.t"
          @update:value="handleUpdateValue($event, index)"
          :options="target_type_option()"
        />

        <n-select
          v-if="value.target.t == 'interface'"
          v-model:value="value.target.link_id"
          :style="{ width: '56%' }"
          :options="wan_link_opts"
          :placeholder="t('flow.target_rule.iface_placeholder')"
        />
        <n-select
          v-else-if="value.target.t == 'netns'"
          v-model:value="value.target.container_name"
          :style="{ width: '56%' }"
          :options="docker_options"
          :placeholder="t('flow.target_rule.container_placeholder')"
        />

        <n-input-number
          v-model:value="value.weight"
          :style="{ width: '20%' }"
          :min="0"
          :step="1"
          :show-button="false"
          :placeholder="t('flow.target_rule.weight_placeholder')"
        />
      </n-input-group>
    </template>
  </n-dynamic-input>
</template>
