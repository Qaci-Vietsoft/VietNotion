/**
 * Mã bookmarklet "Lưu vào VietNotion". Trích tiêu đề, địa chỉ và chữ (phần bôi đen, không thì nội dung
 * chính) ngay trong trình duyệt rồi gửi tới `POST /api/clip`. Địa chỉ và token đi qua `JSON.stringify`
 * nên không thể phá chuỗi mã của bookmarklet.
 */
export function bookmarkletCode(origin: string, token: string, workspace: number): string {
  const config = JSON.stringify({ endpoint: `${origin}/api/clip`, token, workspace });
  const body = `(async()=>{const c=${config};try{const s=window.getSelection().toString().trim();const r0=document.querySelector('article,main')||document.body;const m=(s||r0.innerText).slice(0,60000);const r=await fetch(c.endpoint,{method:'POST',headers:{'content-type':'application/json',authorization:'Bearer '+c.token},body:JSON.stringify({workspace_id:c.workspace,title:document.title,url:location.href,markdown:m})});const j=await r.json().catch(()=>({}));alert(r.ok?'Đã lưu vào VietNotion: '+j.title:'Không lưu được ('+r.status+')')}catch(e){alert('Không kết nối được VietNotion (trang này có thể chặn bookmarklet; hãy dùng tiện ích).')}})()`;
  return `javascript:${encodeURIComponent(body).replace(/%2C/g, ",").replace(/%20/g, " ")}`;
}

/** Lệnh thêm cổng MCP vào Claude Code. */
export function mcpCommand(origin: string): string {
  return `claude mcp add --transport http vietnotion ${origin}/api/mcp --header "Authorization: Bearer <TOKEN>"`;
}

/** Khối cấu hình `mcpServers` cho các client MCP đọc tệp JSON. */
export function mcpConfig(origin: string): string {
  return JSON.stringify(
    { mcpServers: { vietnotion: { type: "http", url: `${origin}/api/mcp`, headers: { Authorization: "Bearer <TOKEN>" } } } },
    null,
    2,
  );
}
