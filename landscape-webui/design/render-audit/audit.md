# 渲染审计

- 目标：https://127.0.0.1:16443
- 设计基准：design-baseline/hig-light-1440.html、design-baseline/hig-light-1100.html、design-baseline/hig-dark-1440.html
- 容差：±2px（几何）/ 其余精确匹配
- 时间：2026-12-05T12:50:58.924Z
- 结果：74/74 通过

| 用例                 | 映射                    | 属性                | 设计稿                      | 应用                    | 结论 |
| -------------------- | ----------------------- | ------------------- | --------------------------- | ----------------------- | ---- |
| 展开态 1440          | rail                    | width               | 256                         | 256                     | 通过 |
| 展开态 1440          | rail                    | height              | 1000                        | 1000                    | 通过 |
| 展开态 1440          | rail                    | borderTopLeftRadius | 0px                         | 0px                     | 通过 |
| 展开态 1440          | rail                    | fontSize            | 13px                        | 14px                    | 通过 |
| 展开态 1440          | rail-item               | width               | 239                         | 239                     | 通过 |
| 展开态 1440          | rail-item               | height              | 32                          | 32                      | 通过 |
| 展开态 1440          | rail-item               | borderTopLeftRadius | 6px                         | 6px                     | 通过 |
| 展开态 1440          | rail-item               | fontSize            | 13px                        | 13px                    | 通过 |
| 展开态 1440          | rail-icon               | width               | 16                          | 16                      | 通过 |
| 展开态 1440          | rail-icon               | height              | 16                          | 16                      | 通过 |
| 展开态 1440          | rail-icon               | borderTopLeftRadius | 0px                         | 0px                     | 通过 |
| 展开态 1440          | rail-icon               | fontSize            | 13px                        | 13px                    | 通过 |
| 展开态 1440          | rail-label              | fontSize            | 13px                        | 13px                    | 通过 |
| 展开态 1440          | rail-label              | lineHeight          | 16px                        | 16px                    | 通过 |
| 展开态 1440          | topbar                  | width               | 1184                        | 1184                    | 通过 |
| 展开态 1440          | topbar                  | height              | 52                          | 52                      | 通过 |
| 展开态 1440          | topbar                  | borderTopLeftRadius | 0px                         | 0px                     | 通过 |
| 展开态 1440          | topbar                  | fontSize            | 13px                        | 14px                    | 通过 |
| 展开态 1440          | panel                   | borderTopLeftRadius | 7px                         | 7px                     | 通过 |
| 展开态 1440          | chip                    | height              | 16                          | 16                      | 通过 |
| 展开态 1440          | chip                    | borderTopLeftRadius | 9999px                      | 999px                   | 通过 |
| 展开态 1440          | chip                    | fontSize            | 10px                        | 10px                    | 通过 |
| 展开态 1440          | chip                    | lineHeight          | 13px                        | 13px                    | 通过 |
| 表单控件 1440        | input                   | height              | 24 · control.height.regular | 24                      | 通过 |
| 表单控件 1440        | input                   | borderTopLeftRadius | 6 · radius.control.regular  | 6px                     | 通过 |
| 表单控件 1440        | input                   | fontSize            | 13 · text.control.regular   | 13px                    | 通过 |
| 表单控件 1440        | select                  | height              | 28 · control.height.large   | 28                      | 通过 |
| 表单控件 1440        | select                  | borderTopLeftRadius | 7 · radius.control.large    | 7px                     | 通过 |
| 表格与标签 1440      | table-row               | height              | 32                          | 33                      | 通过 |
| 表格与标签 1440      | table-row               | fontSize            | 13px                        | 13px                    | 通过 |
| 表格与标签 1440      | table-row               | lineHeight          | 16px                        | 16px                    | 通过 |
| 表格与标签 1440      | table-head              | height              | 30                          | 30                      | 通过 |
| 表格与标签 1440      | table-head              | fontSize            | 11px                        | 11px                    | 通过 |
| 表格与标签 1440      | table-head              | lineHeight          | 14px                        | 14px                    | 通过 |
| 表格与标签 1440      | tag                     | height              | 16                          | 16                      | 通过 |
| 表格与标签 1440      | tag                     | borderTopLeftRadius | 9999px                      | 999px                   | 通过 |
| 表格与标签 1440      | tag                     | fontSize            | 10px                        | 10px                    | 通过 |
| 表格与标签 1440      | tag                     | lineHeight          | 13px                        | 13px                    | 通过 |
| 图标按钮 1440        | icon-button             | height              | 24 · control.height.regular | 24                      | 通过 |
| 图标按钮 mihomo 1440 | icon-button             | height              | 24 · control.height.regular | 24                      | 通过 |
| DNS 指标卡 1440      | dns-card                | borderTopLeftRadius | 7px                         | 7px                     | 通过 |
| DNS 指标卡 1440      | dns-panel               | borderTopLeftRadius | 7px                         | 7px                     | 通过 |
| 折叠态 1100          | rail                    | width               | 76                          | 76                      | 通过 |
| 折叠态 1100          | rail                    | height              | 900                         | 900                     | 通过 |
| 折叠态 1100          | rail                    | borderTopLeftRadius | 0px                         | 0px                     | 通过 |
| 折叠态 1100          | rail                    | fontSize            | 13px                        | 14px                    | 通过 |
| 折叠态 1100          | rail-item               | width               | 59                          | 59                      | 通过 |
| 折叠态 1100          | rail-item               | height              | 32                          | 32                      | 通过 |
| 折叠态 1100          | rail-item               | borderTopLeftRadius | 6px                         | 6px                     | 通过 |
| 折叠态 1100          | rail-item               | fontSize            | 13px                        | 13px                    | 通过 |
| 折叠态 1100          | rail-icon               | width               | 16                          | 16                      | 通过 |
| 折叠态 1100          | rail-icon               | height              | 16                          | 16                      | 通过 |
| 折叠态 1100          | rail-icon               | borderTopLeftRadius | 0px                         | 0px                     | 通过 |
| 折叠态 1100          | rail-icon               | fontSize            | 13px                        | 13px                    | 通过 |
| 暗色 1440            | rail                    | width               | 256                         | 256                     | 通过 |
| 暗色 1440            | rail                    | height              | 1000                        | 1000                    | 通过 |
| 暗色 1440            | rail                    | borderTopLeftRadius | 0px                         | 0px                     | 通过 |
| 暗色 1440            | rail                    | fontSize            | 13px                        | 14px                    | 通过 |
| 暗色 1440            | panel                   | borderTopLeftRadius | 7px                         | 7px                     | 通过 |
| 页面标题 1440        | page-title              | fontSize            | 17 · text.title             | 17px                    | 通过 |
| 关于页标题 1440      | page-title              | fontSize            | 17 · text.title             | 17px                    | 通过 |
| 关于页标题 1440      | section-title           | fontSize            | 15 · text.body              | 15px                    | 通过 |
| 卡片标题 1440        | card-title              | fontSize            | 15 · text.body              | 15px                    | 通过 |
| 空态 1440            | empty-desc              | fontSize            | 13 · text.control.regular   | 13px                    | 通过 |
| 空态 1440            | empty-hint              | fontSize            | 13 · text.control.regular   | 13px                    | 通过 |
| 错误页 1440          | status-title            | fontSize            | 17 · text.title             | 17px                    | 通过 |
| 错误页 1440          | status-action           | height              | 28 · control.height.large   | 28                      | 通过 |
| 侧栏选中 1440        | parent-aria-current     | aria-current        | 属性不存在                  | null                    | 通过 |
| 侧栏选中 1440        | child-aria-current      | aria-current        | page                        | page                    | 通过 |
| 侧栏选中 1440        | parent-bg               | backgroundColor     | rgba(0, 0, 0, 0)            | rgba(0, 0, 0, 0)        | 通过 |
| 侧栏选中 1440        | child-bg                | backgroundColor     | ≠ rgba(0, 0, 0, 0)          | rgba(0, 122, 255, 0.12) | 通过 |
| 主题菜单 1440        | bg-section-border       | borderTopStyle      | solid                       | solid                   | 通过 |
| 主题菜单 1440        | bg-section-border-width | borderTopWidth      | ≠ 0px                       | 1px                     | 通过 |
| 主题菜单 1440        | bg-off-label            | text                | 无                          | None                    | 无   | 通过 |

0 项未达标。
