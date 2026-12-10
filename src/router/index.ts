import { createRouter, createWebHashHistory } from "vue-router";

const router = createRouter({
  history: createWebHashHistory(),
  routes: [
    { path: "/", redirect: "/perfis" },
    { path: "/perfis", name: "perfis", component: () => import("../views/ProfilesView.vue") },
    { path: "/analise", name: "analise", component: () => import("../views/AnalysisView.vue") },
    { path: "/comparar", redirect: "/grupo" },
    { path: "/grupo", name: "grupo", component: () => import("../views/GroupView.vue") },
    { path: "/roleta", name: "roleta", component: () => import("../views/RouletteView.vue") },
    // as configurações viraram um modal (aberto pela barra lateral)
    { path: "/config", redirect: "/perfis" },
  ],
});

export default router;
