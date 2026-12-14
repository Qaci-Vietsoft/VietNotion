// Tiện ích lưu trang web vào VietNotion. Trích nội dung ngay trong trình duyệt rồi gửi tới
// POST /api/clip; máy chủ VietNotion không tự đi tải trang web nào.
const $ = (id) => document.getElementById(id);
const fields = ["server", "token", "workspace", "parent"];

chrome.storage.sync.get(fields, (saved) => {
  for (const key of fields) if (saved[key]) $(key).value = saved[key];
});

function say(text, isError = false) {
  const el = $("status");
  el.textContent = text;
  el.className = isError ? "error" : "";
}

// Chạy trong trang đang xem: ưu tiên phần bôi đen, không thì nội dung chính.
function extract() {
  const selection = window.getSelection().toString().trim();
  const root = document.querySelector("article, main") || document.body;
  return { title: document.title, url: location.href, text: selection || root.innerText };
}

$("save").addEventListener("click", async () => {
  const values = Object.fromEntries(fields.map((key) => [key, $(key).value.trim()]));
  chrome.storage.sync.set(values);
  if (!values.server || !values.token || !values.workspace) return say("Điền địa chỉ, token và mã không gian.", true);
  try {
    const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
    const [{ result }] = await chrome.scripting.executeScript({ target: { tabId: tab.id }, func: extract });
    const body = {
      workspace_id: Number(values.workspace),
      title: result.title,
      url: result.url,
      // 60 000 ký tự ≈ tối đa ~180 KB UTF-8, dưới giới hạn 200 KB của máy chủ.
      markdown: result.text.slice(0, 60000),
    };
    if (values.parent) body.parent_page_id = Number(values.parent);
    say("Đang lưu…");
    const response = await fetch(values.server.replace(/\/+$/, "") + "/api/clip", {
      method: "POST",
      headers: { "content-type": "application/json", authorization: "Bearer " + values.token },
      body: JSON.stringify(body),
    });
    if (response.ok) return say("Đã lưu: " + (await response.json()).title);
    say(`Không lưu được (${response.status}): ${await response.text()}`, true);
  } catch (error) {
    say("Lỗi: " + error.message, true);
  }
});
