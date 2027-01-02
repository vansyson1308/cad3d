// How a draft or a milestone stands with the approval of its figures: the words for it, and the page
// where a person gives it.

/** The shape beside the word, and the word. */
export const STATES = {
  pending: ['rule', 'Chờ duyệt'],
  approved: ['ok', 'Đã duyệt'],
  stale: ['caution', 'Cần duyệt lại'],
  legacy: ['caution', 'Mốc cũ, chưa có bằng chứng duyệt'],
};
export const REASONS = {
  never: 'Chưa ai duyệt bản này.',
  edited: 'Số liệu đã đổi sau lần duyệt trước.',
  sourceChanged: 'Bản vẽ hoặc nguồn đối chiếu đã đổi sau lần duyệt trước.',
  movedStore: 'Dự án được chép từ thư mục dữ liệu khác, nên lần duyệt ở đó không dùng ở đây.',
  altered: 'Ghi nhận duyệt không còn nguyên vẹn, nên không dùng được.',
  noEvidence: 'Mốc này lưu khi chưa có quy trình duyệt, hoặc đến từ bản nhân hay tệp.',
};
/** Where the draft of project `id` is approved, or its `revision`. */
export const approvalPage = (id, revision = null) => `approve.html#project=${id}${revision ? `&revision=${revision}` : ''}`;
