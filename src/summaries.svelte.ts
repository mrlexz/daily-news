import { api } from "./api";

/** Khả năng tóm tắt trên máy này, dùng chung cho mọi màn hình. */
export const summaries = $state({ auto: false, status: "" });

export const refreshSummaries = () => api.summaryStatus().then((s) => void Object.assign(summaries, s));
