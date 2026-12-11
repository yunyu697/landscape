# 渲染审计

- 目标：https://172.22.227.13:16443
- 设计基准：design-baseline/hig-light-1440.html、design-baseline/hig-light-1100.html、design-baseline/hig-dark-1440.html
- 容差：±2px（几何）/ 其余精确匹配
- 时间：2026-12-11T14:06:31.933Z
- 结果：71/74 通过

| 用例                 | 映射                    | 属性                | 设计稿                      | 应用                    | 结论     |
| -------------------- | ----------------------- | ------------------- | --------------------------- | ----------------------- | -------- |
| 展开态 1440          | rail                    | width               | 248                         | 248                     | 通过     |
| 展开态 1440          | rail                    | height              | 1000                        | 1000                    | 通过     |
| 展开态 1440          | rail                    | borderTopLeftRadius | 0px                         | 0px                     | 通过     |
| 展开态 1440          | rail                    | fontSize            | 13px                        | 14px                    | 通过     |
| 展开态 1440          | rail-item               | width               | 227                         | 227                     | 通过     |
| 展开态 1440          | rail-item               | height              | 32                          | 27                      | **不符** |
| 展开态 1440          | rail-item               | borderTopLeftRadius | 10px                        | 10px                    | 通过     |
| 展开态 1440          | rail-item               | fontSize            | 13px                        | 13px                    | 通过     |
| 展开态 1440          | rail-icon               | width               | 16                          | 10                      | **不符** |
| 展开态 1440          | rail-icon               | height              | 16                          | 10                      | **不符** |
| 展开态 1440          | rail-icon               | borderTopLeftRadius | 0px                         | 0px                     | 通过     |
| 展开态 1440          | rail-icon               | fontSize            | 13px                        | 13px                    | 通过     |
| 展开态 1440          | rail-label              | fontSize            | 13px                        | 13px                    | 通过     |
| 展开态 1440          | rail-label              | lineHeight          | 16px                        | 16px                    | 通过     |
| 展开态 1440          | topbar                  | width               | 1192                        | 1192                    | 通过     |
| 展开态 1440          | topbar                  | height              | 56                          | 56                      | 通过     |
| 展开态 1440          | topbar                  | borderTopLeftRadius | 0px                         | 0px                     | 通过     |
| 展开态 1440          | topbar                  | fontSize            | 13px                        | 14px                    | 通过     |
| 展开态 1440          | panel                   | borderTopLeftRadius | 14px                        | 14px                    | 通过     |
| 展开态 1440          | chip                    | height              | 22                          | 22                      | 通过     |
| 展开态 1440          | chip                    | borderTopLeftRadius | 9999px                      | 999px                   | 通过     |
| 展开态 1440          | chip                    | fontSize            | 11px                        | 11px                    | 通过     |
| 展开态 1440          | chip                    | lineHeight          | 14px                        | 14px                    | 通过     |
| 表单控件 1440        | input                   | height              | 32 · control.height.regular | 32                      | 通过     |
| 表单控件 1440        | input                   | borderTopLeftRadius | 10 · radius.control.regular | 10px                    | 通过     |
| 表单控件 1440        | input                   | fontSize            | 13 · text.control.regular   | 13px                    | 通过     |
| 表单控件 1440        | select                  | height              | 32 · control.height.regular | 32                      | 通过     |
| 表单控件 1440        | select                  | borderTopLeftRadius | 10 · radius.control.regular | 10px                    | 通过     |
| 表格与标签 1440      | table-row               | height              | 32                          | 32                      | 通过     |
| 表格与标签 1440      | table-row               | fontSize            | 13px                        | 13px                    | 通过     |
| 表格与标签 1440      | table-row               | lineHeight          | 16px                        | 16px                    | 通过     |
| 表格与标签 1440      | table-head              | height              | 30                          | 30                      | 通过     |
| 表格与标签 1440      | table-head              | fontSize            | 11px                        | 11px                    | 通过     |
| 表格与标签 1440      | table-head              | lineHeight          | 14px                        | 14px                    | 通过     |
| 表格与标签 1440      | tag                     | height              | 22                          | 22                      | 通过     |
| 表格与标签 1440      | tag                     | borderTopLeftRadius | 9999px                      | 999px                   | 通过     |
| 表格与标签 1440      | tag                     | fontSize            | 11px                        | 11px                    | 通过     |
| 表格与标签 1440      | tag                     | lineHeight          | 14px                        | 14px                    | 通过     |
| 图标按钮 1440        | icon-button             | height              | 32 · control.height.regular | 32                      | 通过     |
| 图标按钮 mihomo 1440 | icon-button             | height              | 32 · control.height.regular | 32                      | 通过     |
| DNS 指标卡 1440      | dns-card                | borderTopLeftRadius | 14px                        | 14px                    | 通过     |
| DNS 指标卡 1440      | dns-panel               | borderTopLeftRadius | 14px                        | 14px                    | 通过     |
| 折叠态 1100          | rail                    | width               | 76                          | 76                      | 通过     |
| 折叠态 1100          | rail                    | height              | 900                         | 900                     | 通过     |
| 折叠态 1100          | rail                    | borderTopLeftRadius | 0px                         | 0px                     | 通过     |
| 折叠态 1100          | rail                    | fontSize            | 13px                        | 14px                    | 通过     |
| 折叠态 1100          | rail-item               | width               | 55                          | 55                      | 通过     |
| 折叠态 1100          | rail-item               | height              | 32                          | 32                      | 通过     |
| 折叠态 1100          | rail-item               | borderTopLeftRadius | 10px                        | 10px                    | 通过     |
| 折叠态 1100          | rail-item               | fontSize            | 13px                        | 13px                    | 通过     |
| 折叠态 1100          | rail-icon               | width               | 16                          | 16                      | 通过     |
| 折叠态 1100          | rail-icon               | height              | 16                          | 16                      | 通过     |
| 折叠态 1100          | rail-icon               | borderTopLeftRadius | 0px                         | 0px                     | 通过     |
| 折叠态 1100          | rail-icon               | fontSize            | 13px                        | 13px                    | 通过     |
| 暗色 1440            | rail                    | width               | 248                         | 248                     | 通过     |
| 暗色 1440            | rail                    | height              | 1000                        | 1000                    | 通过     |
| 暗色 1440            | rail                    | borderTopLeftRadius | 0px                         | 0px                     | 通过     |
| 暗色 1440            | rail                    | fontSize            | 13px                        | 14px                    | 通过     |
| 暗色 1440            | panel                   | borderTopLeftRadius | 14px                        | 14px                    | 通过     |
| 页面标题 1440        | page-title              | fontSize            | 17 · text.title             | 17px                    | 通过     |
| 关于页标题 1440      | page-title              | fontSize            | 17 · text.title             | 17px                    | 通过     |
| 关于页标题 1440      | section-title           | fontSize            | 15 · text.body              | 15px                    | 通过     |
| 卡片标题 1440        | card-title              | fontSize            | 16 · text.cardTitle         | 16px                    | 通过     |
| 空态 1440            | empty-desc              | fontSize            | 13 · text.control.regular   | 13px                    | 通过     |
| 空态 1440            | empty-hint              | fontSize            | 13 · text.control.regular   | 13px                    | 通过     |
| 错误页 1440          | status-title            | fontSize            | 17 · text.title             | 17px                    | 通过     |
| 错误页 1440          | status-action           | height              | 32 · control.height.regular | 32                      | 通过     |
| 侧栏选中 1440        | parent-aria-current     | aria-current        | 属性不存在                  | null                    | 通过     |
| 侧栏选中 1440        | child-aria-current      | aria-current        | page                        | page                    | 通过     |
| 侧栏选中 1440        | parent-bg               | backgroundColor     | rgba(0, 0, 0, 0)            | rgba(0, 0, 0, 0)        | 通过     |
| 侧栏选中 1440        | child-bg                | backgroundColor     | ≠ rgba(0, 0, 0, 0)          | rgba(12, 128, 114, 0.1) | 通过     |
| 主题菜单 1440        | bg-section-border       | borderTopStyle      | solid                       | solid                   | 通过     |
| 主题菜单 1440        | bg-section-border-width | borderTopWidth      | ≠ 0px                       | 1px                     | 通过     |
| 主题菜单 1440        | bg-off-label            | text                | 无                          | None                    | 无       | 通过 |

## 未达标项

- 展开态 1440 / rail-item / height：设计 32，实测 27
- 展开态 1440 / rail-icon / width：设计 16，实测 10
- 展开态 1440 / rail-icon / height：设计 16，实测 10
