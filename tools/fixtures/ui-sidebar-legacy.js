function Sidebar() {
  const isSilver = useFusion((s) => s.silver);
  const hasSilverUpdates = useStore((s) => s.moduleCatalog?.offers.some((o) => o.state === "update") || s.filterOffer?.state === "update");
  const t2 = useT$1();
  const page = useStore$1((s) => s.page);
  const setPage = useStore$1((s) => s.setPage);
  const collapsed = useStore$1((s) => s.sidebarCollapsed);
  const setCollapsed = useStore$1((s) => s.setSidebarCollapsed);
  const updateAvailable = useStore$1((s) => s.updateInfo?.state === "available");
  const moduleUpdates = useStore$1((s) => pendingModuleUpdates(s.moduleCatalog, s.status).length);
  const filterUpdate = useStore$1((s) => s.filterOffer?.state === "update");
  const flagged = (id) => isSilver ? id === "update" && (!!hasSilverUpdates || updateAvailable) : id === "update" && (updateAvailable || moduleUpdates > 0) || id === "filters" && filterUpdate;
  const toggle = /* @__PURE__ */ jsxRuntimeExports.jsx(
    "button",
    {
      type: "button",
      className: "sidebar-toggle",
      "aria-expanded": !collapsed,
      "aria-label": collapsed ? t2("展开左侧导航栏", "Mở rộng thanh bên") : t2("收起左侧导航栏", "Thu gọn thanh bên"),
      title: collapsed ? t2("展开侧边栏", "Mở rộng thanh bên") : t2("收起侧边栏", "Thu gọn thanh bên"),
      onClick: () => setCollapsed(!collapsed),
      children: /* @__PURE__ */ jsxRuntimeExports.jsx(ChevronLeft, { size: isSilver ? 13 : 15 })
    }
  );
  if (isSilver) {
    const item22 = ({ page: id, zh, en, silverIcon: Icon2 }) => /* @__PURE__ */ jsxRuntimeExports.jsxs(
      "button",
      {
        type: "button",
        className: `nav-item ${page === id ? "on" : ""}`,
        title: collapsed ? t2(zh, en) : void 0,
        "aria-label": t2(zh, en),
        onClick: () => setPage(id),
        children: [
          /* @__PURE__ */ jsxRuntimeExports.jsx(Icon2, { size: 18 }),
          /* @__PURE__ */ jsxRuntimeExports.jsx("span", { className: "nav-label", children: t2(zh, en) }),
          flagged(id) && /* @__PURE__ */ jsxRuntimeExports.jsx("i", { className: "nav-update-dot", "aria-label": t2("有可用更新", "Có bản cập nhật") })
        ]
      },
      id
    );
    return /* @__PURE__ */ jsxRuntimeExports.jsx("div", { className: "silver-view sp-shell", children: /* @__PURE__ */ jsxRuntimeExports.jsx("nav", { className: `sidebar nav ${collapsed ? "is-collapsed" : ""}`, "aria-label": t2("主导航", "Điều hướng chính"), children: /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "nav-scroll", children: [
      /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "nav-group", children: [
        /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "nav-cap-row", children: [
          /* @__PURE__ */ jsxRuntimeExports.jsx("span", { className: "nav-cap", children: t2("导航", "DANH MỤC") }),
          toggle
        ] }),
        withIcons(PRIMARY_NAV).map(item22)
      ] }),
      /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "nav-group", children: [
        /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "nav-sep", "aria-hidden": "true", children: [
          /* @__PURE__ */ jsxRuntimeExports.jsx("span", { className: "nav-cap", children: t2("系统", "HỆ THỐNG") }),
          /* @__PURE__ */ jsxRuntimeExports.jsx("i", { className: "nav-sep-line" })
        ] }),
        withIcons(SYSTEM_NAV).map(item22)
      ] })
    ] }) }) });
  }
  const item2 = ({ page: id, zh, en, icon: Icon2 }) => /* @__PURE__ */ jsxRuntimeExports.jsxs(
    "button",
    {
      type: "button",
      className: `nav-item ${page === id ? "active" : ""} ${flagged(id) ? "has-update" : ""}`,
      title: collapsed ? t2(zh, en) : void 0,
      "aria-label": t2(zh, en),
      onClick: () => setPage(id),
      children: [
        /* @__PURE__ */ jsxRuntimeExports.jsxs("span", { className: "nav-icon", children: [
          /* @__PURE__ */ jsxRuntimeExports.jsx(Icon2, { size: 18, strokeWidth: 2.3 }),
          flagged(id) && /* @__PURE__ */ jsxRuntimeExports.jsx("span", { className: "nav-update-dot", "aria-hidden": "true" })
        ] }),
        /* @__PURE__ */ jsxRuntimeExports.jsx("span", { className: "nav-label", children: t2(zh, en) }),
        flagged(id) && /* @__PURE__ */ jsxRuntimeExports.jsx("span", { className: "nav-update-badge", children: id === "filters" ? t2("更新", "Cập nhật") : t2("有更新", "Có bản mới") })
      ]
    },
    id
  );
  return /* @__PURE__ */ jsxRuntimeExports.jsxs("nav", { className: `sidebar ${collapsed ? "is-collapsed" : ""}`, "aria-label": t2("主导航", "Điều hướng chính"), children: [
    /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "sidebar-top", children: [
      /* @__PURE__ */ jsxRuntimeExports.jsx("span", { className: "sidebar-top-label", children: t2("导航", "DANH MỤC") }),
      toggle
    ] }),
    /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "sidebar-items", children: [
      withIcons(PRIMARY_NAV).map(item2),
      /* @__PURE__ */ jsxRuntimeExports.jsxs("div", { className: "sidebar-sep", "aria-hidden": "true", children: [
        /* @__PURE__ */ jsxRuntimeExports.jsx("span", { children: t2("系统", "HỆ THỐNG") }),
        /* @__PURE__ */ jsxRuntimeExports.jsx("i", {})
      ] }),
      withIcons(SYSTEM_NAV).map(item2)
    ] })
  ] });
}
