import { createRouter, createWebHashHistory } from "vue-router";

const router = createRouter({
  history: createWebHashHistory(),
  routes: [
    { path: "/", redirect: "/perfis" },
    { path: "/perfis", name: "perfis", component: () => import("../views/ProfilesView.vue"), meta: { order: 0 } },
    { path: "/analise", name: "analise", component: () => import("../views/AnalysisView.vue"), meta: { order: 1 } },
    { path: "/comparar", redirect: "/grupo" },
    { path: "/grupo", name: "grupo", component: () => import("../views/GroupView.vue"), meta: { order: 2 } },
    { path: "/roleta", name: "roleta", component: () => import("../views/RouletteView.vue"), meta: { order: 3 } },
    // as configurações viraram um modal (aberto pela barra lateral)
    { path: "/config", redirect: "/perfis" },
  ],
});

export default router;
