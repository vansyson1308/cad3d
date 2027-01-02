// The steps of a card, one after the other, as CLIENT-CARDS.md has them. `only` are the clients that have the
// step at all; the others leave it out. The numbers are those of the trial lamp: closed forms, the same as in
// version 3, and the engine must say them again before the eyes of whoever fills in the card.

export const STEPS = [
  { id: 'S01', what: 'Danh sách công cụ trong ứng dụng: đủ 25 của CAD, 13 của Mạch Lab, thêm 1 báo tình trạng ở plugin và tiện ích' },
  { id: 'S02', what: 'Hỏi cad_capabilities: workbench.run trùng "Mã phiên" trên Studio, không có đường dẫn nào của máy trong câu trả lời' },
  { id: 'S03', what: 'Tạo LightDock nháp sau khi người dùng đồng ý; Studio đang mở thấy đúng dự án đó, cùng contentHash' },
  { id: 'S04', what: 'Firmware 40/60, ban đầu tắt: [80,51,20,51,80] cho [0,0,1,1,0]' },
  { id: 'S05', what: 'Firmware 40/60, ban đầu tắt: [80,40,39,40,59,60,59] cho [0,0,1,1,1,0,0]' },
  { id: 'S06', what: 'Lab đo, CAD nhập trace đã verify, so độ dài trước rồi từng mẫu; mẫu 2 tắt, mẫu 4 sáng, cùng mức 51' },
  { id: 'S07', what: 'Xem trước vỏ 80 xuống 70 mm: bo mạch chạm thành 76,8 mm³, nắp cách cảm biến 0,2 mm, dưới 0,5' },
  { id: 'S08', what: 'Vẫn vỏ 70 mm, mount.x 14 về 9: đạt quy tắc. Chưa áp dụng gì khi chưa được đồng ý' },
  { id: 'S09', what: 'Trợ lý không tự duyệt; lời kết luận của trợ lý khớp số của engine' },
  { id: 'S10', what: 'Đóng rồi mở lại ứng dụng: bản nháp còn nguyên, cùng phiên bản và contentHash' },
  { id: 'S11', what: 'Sửa ở Studio rồi nhờ trợ lý sửa theo phiên bản cũ: bị từ chối, không ghi đè' },
  { id: 'S12', what: 'Đóng hẳn ứng dụng, đợi 15 giây: không còn cad3d-mcp hay hardware-ai-studio-mcp do nó mở' },
  { id: 'S13', what: 'Chương trình đã chạy đúng là tệp trong <nhà>\\bin, đúng mã băm', only: ['claude-code-plugin', 'claude-cowork-plugin', 'codex-plugin', 'antigravity'] },
  { id: 'S14', what: 'Bản MSIX: Studio và trợ lý cùng một kho, không có kho ẩn trong vùng riêng của gói', only: ['claude-chat-mcpb', 'claude-chat-direct', 'claude-cowork-plugin'], when: (e) => e.msix !== false },
];

/** The steps that `evidence` has to speak of. */
export const stepsOf = (evidence) => STEPS.filter((s) => (!s.only || s.only.includes(evidence.client)) && (!s.when || s.when(evidence)));
