import { createRouter, createWebHashHistory } from "vue-router";

const router = createRouter({
  history: createWebHashHistory(),
  routes: [
    { path: "/", redirect: "/perfis" },
    { path: "/perfis", name: "perfis", component: () => import("../views/ProfilesView.vue") },
    { path: "/analise", name: "analise", component: () => import("../views/AnalysisView.vue") },
    { path: "/comparar", redirect: "/grupo" },
    { path: "/grupo", name: "grupo", component: () => import("../views/GroupView.vue") },
    { path: "/config", name: "config", component: () => import("../views/SettingsView.vue") },
  ],
});

export default router;
