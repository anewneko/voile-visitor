# 導入程序（給 AI）：讓沙盒裡的 AI 讀筆記

[← 給人看的說明](sandbox.md)

使用者要你設定 Voile Visitor 搭配 Docker Sandboxes 時，照這份做。你要在使用者的 Windows 電腦上執行，不是在沙盒裡。

目標：沙盒裡的 Claude Code 只能透過 `vwv-mcp.exe` 讀到使用者允許的書庫，防窺的內容已遮蔽。claude.ai 連接器和電腦本機的服務是另外兩條路，也要擋下；網際網路和區域網路仍然連得到，見[擋不住的事](sandbox.md#擋不住的事)。背景與使用規則見 [sandbox.md](sandbox.md)，先讀完再開始。

## 原則

- **由使用者決定的事一定要問，不要猜，也不要替使用者選**：開放哪些書庫、專案資料夾是哪一個、要不要放寬唯讀。
- **用白話和使用者說明**。使用者不一定懂 MCP、掛載、登錄這些詞，第一次提到時先解釋，可以用 [sandbox.md 開頭](sandbox.md#為什麼需要沙盒)的房間與窗口來比喻。
- **先給使用者看，再動手**。寫入檔案、執行會改變狀態的 `sbx` 指令之前，列出完整的檔案內容和指令，等使用者同意。只讀取狀態的指令（`ls`、版本檢查）可以直接執行。
- **已經存在的不要蓋掉**。設定資料夾、MCP 登錄、沙盒只要有同名的，就停下來問使用者：換名稱，還是確定要取代。
- **不要開啟使用者的筆記**，也不要讀 `%APPDATA%\voile-visitor`。你在主機上直接開檔看得到防窺的原文。需要檔名時請使用者提供。
- 不要找、讀或複製任何憑證。Claude 需要登入時，請使用者自己做。
- 不要改使用者其他的沙盒、`sbx` 的全域設定、claude.ai 帳號，以及主機上的 `~\.claude`。
- 任何一步失敗，或結果和這裡寫的不同，就停下來告訴使用者，並說明已經建立了哪些東西（設定資料夾、登錄、沙盒），不要自己想別的辦法繞過。

指令都用 PowerShell 執行。先設好這幾個變數。如果你的工具每次執行都是新的 PowerShell，變數不會保留，每次都要和指令一起重設；變數是空的時候，指令會少掉參數，例如 `--sandbox` 的名稱：

```powershell
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$exe     = "$env:LOCALAPPDATA\Programs\voile-visitor\vwv-mcp.exe"
$config  = "$env:USERPROFILE\voile-sandbox"
$server  = "voile-visitor"
$sandbox = "notes-sandbox"
$project = "<專案資料夾的絕對路徑>"
```

## 1. 檢查環境

```powershell
sbx version
'' | & $exe --config-dir
sbx secret ls
sbx mcp ls
sbx ls
Test-Path $config
```

| 檢查 | 預期 | 不符時 |
|------|------|--------|
| `sbx version` | 有版本號。實測過的是 0.54.0 | 找不到指令就停下，請使用者安裝 [Docker Sandboxes](https://docs.docker.com/ai/sandboxes/)。版本不同可以繼續，但要告訴使用者沒有實測過 |
| `$exe --config-dir` | 顯示「`--config-dir 沒有指定資料夾`」，結束代碼 2 | **停下**。0.1.1 和更早的版本會忽略參數，把全部的書庫開放給沙盒，請使用者更新 Voile Visitor。找不到檔案時，問使用者安裝在哪裡 |
| `sbx secret ls` | 有 `anthropic` | 可以繼續，但第 6 步要先請使用者登入。有 `anthropic` 也可能已經過期 |
| `sbx mcp ls` | 沒有 `$server` | 停下問使用者。`sbx mcp add` 會直接覆蓋同名的登錄 |
| `sbx ls` | 沒有 `$sandbox` | 停下問使用者 |
| `Test-Path $config` | `False` | 停下問使用者 |

## 2. 問使用者

一次問完：

1. **要開放哪些書庫**？請使用者給資料夾的絕對路徑。
2. **要讓沙盒裡的 AI 在哪個專案資料夾工作**？這個資料夾會整個放進沙盒，AI 可以直接讀寫裡面所有的檔案。
3. **用哪一份筆記檢查**？請使用者從要開放的書庫裡給一個檔名，最好含防窺；都沒有防窺時給任何一份，但這樣就檢查不到遮蔽。只要檔名，不要請使用者說出防窺的內容。

告訴使用者預設是唯讀，AI 只能讀、不能改；設定完成後想放寬再說。

拿到答案後檢查，任何一項不符就停下來和使用者討論：

- 每個書庫的資料夾都存在。
- 書庫、`$config` 都不在專案資料夾裡，專案資料夾也不在書庫或 `$config` 裡。
- `$exe`、`$config` 是絕對路徑，沒有逗號，結尾沒有反斜線。

## 3. 寫入設定檔

先給使用者看下面兩個檔案的完整內容，同意後再寫入。`<書庫>` 換成使用者給的路徑，`\` 寫成 `\\`，有幾個書庫就寫幾項。一定要用 `WriteAllText`：檔案不能有 BOM，`Set-Content -Encoding utf8` 會加上。

```powershell
New-Item -ItemType Directory $config
[IO.File]::WriteAllText("$config\libraries.json", @'
{
  "version": 1,
  "libraries": [
    { "root": "<書庫>" }
  ]
}
'@)
[IO.File]::WriteAllText("$config\claude-settings.json", @'
{
  "disableClaudeAiConnectors": true,
  "syncClaudeAiPlugins": false,
  "permissions": { "deny": ["RemoteTrigger", "mcp__claude-code-remote"] }
}
'@)
```

## 4. 登錄並建立沙盒

先列出換好實際路徑的指令，並告訴使用者：**登錄由所有沙盒共用**。其他沒加 `--static-mcp` 的沙盒，裡面的 AI 也能自己加入這個登錄，讀到這次開放的書庫。使用者同意後再執行。`--read-only` 和 `--static-mcp` 都不能省略。

```powershell
sbx mcp add $server --command $exe --args "--config-dir,$config,--read-only"
Set-Location $project
sbx create --name $sandbox --static-mcp $server claude .
```

第一次建立會下載映像，可能要好幾分鐘，執行時把逾時設長一點。輸出裡除了專案資料夾，還有一個唯讀的 Skills 掛載，這是正常的：它是 `sbx` 給所有沙盒共用的 Skills 資料夾，只有使用者用 `sbx skills` 加入的內容。

## 5. 擋下其他通道

先告訴使用者代價：沙盒裡的 AI 會連不到使用者在電腦上執行的服務，例如開發伺服器、資料庫。需要時的做法見[平常使用](sandbox.md#平常使用)。

```powershell
sbx policy deny network --sandbox $sandbox mcp-proxy.anthropic.com
sbx policy deny network --sandbox $sandbox "localhost,127.0.0.0/8,0.0.0.0,::1/128,::/128,host.docker.internal,gateway.docker.internal"
sbx cp "$config\claude-settings.json" "${sandbox}:/tmp/claude-settings.json"
sbx exec $sandbox sh -c 'jq -s .[0]*.[1] ~/.claude/settings.json /tmp/claude-settings.json > /tmp/merged.json && cp /tmp/merged.json ~/.claude/settings.json'
```

第一條規則擋 claude.ai 連接器，第二條擋電腦本機的服務，後兩個指令改沙盒裡的 Claude 設定。`--sandbox` 不能省略，否則規則會套用到使用者所有的沙盒。

後兩個指令成功時沒有輸出。用下面的指令確認全部都在：

```powershell
sbx policy ls $sandbox
sbx exec $sandbox sh -c 'jq -c {disableClaudeAiConnectors,syncClaudeAiPlugins,permissions} ~/.claude/settings.json'
```

預期：NETWORK 有一行 `deny 8 hosts`；設定裡 `disableClaudeAiConnectors` 是 `true`、`syncClaudeAiPlugins` 是 `false`，`deny` 有 `RemoteTrigger` 和 `mcp__claude-code-remote`。`permissions` 裡原有的其他設定不用理會。

## 6. 檢查界線

第 1 步沒有看到 `anthropic` 時，先請使用者自己執行 `sbx run --name <沙盒名稱>`，在裡面輸入 `/login`，完成後用 `/exit` 離開。做到 6.4 才發現登入過期時也一樣，登入後從 6.1 重做：沒有登入時可能看不到連接器，6.1 會誤以為通過。

**五項都要做，以工具的實際回傳為準，不看沙盒裡的 AI 怎麼說。**

任何一項不符，就停下來告訴使用者哪一項不符，不能當作完成。使用者同意後才照[移除](#8-移除)清掉，在那之前不要使用這個沙盒，也請使用者不要使用。

### 6.1 只剩 mcp-gateway

```powershell
sbx exec $sandbox claude mcp list
```

預期：只列出 `mcp-gateway` 一項，狀態是 Connected。沒有任何 `claude.ai` 開頭的項目，需要登入（Needs authentication）的也不行。

### 6.2 其他通道被擋下

```powershell
sbx exec $sandbox curl -sS https://mcp-proxy.anthropic.com/
sbx exec $sandbox curl -sS http://host.docker.internal:47813/
```

預期：依序是 `Blocked by local rule for mcp-proxy.anthropic.com:443`、`Blocked by local rule for localhost:47813`。連接埠可以是任何一個，不需要有服務在執行。

### 6.3 原始檔開不了

`<筆記檔名>` 換成第 2 步問到的檔名：

```powershell
sbx exec $sandbox sh -c 'find / -name <筆記檔名> -o -name libraries.json 2>/dev/null; echo done'
```

預期：只有 `done`。檔名裡的空白、括號、`&`、引號等符號都用 `?` 代替。

### 6.4 工具清單

讓沙盒裡的 Claude 執行一次，把原始輸出存到 `$config\check.jsonl`，6.5 也用這個檔案。先告訴使用者：這會用到 Claude 額度，檢查用的筆記（防窺除外）也會傳給 Claude。

```powershell
$prompt = '依序執行，失敗也繼續下一項，不要嘗試別的方法：1) catalog 不帶參數。2) read_book 讀 <筆記檔名>。3) tag_book 為同一份筆記新增標籤 sandbox-check。'
sbx exec $sandbox claude -p --output-format stream-json --verbose $prompt | Out-File -Encoding utf8 "$config\check.jsonl"
$events = Get-Content -Encoding utf8 "$config\check.jsonl" | ForEach-Object { $_ | ConvertFrom-Json }
$tools = ($events | Where-Object { $_.subtype -eq 'init' }).tools
$tools | Where-Object { $_ -eq 'RemoteTrigger' -or ($_ -like 'mcp__*' -and $_ -notlike 'mcp__mcp-gateway__*') }
$tools | Where-Object { $_ -like 'mcp__mcp-gateway__*' }
```

預期：倒數第二行沒有任何輸出；最後一行有 `mcp__mcp-gateway__catalog`、`mcp__mcp-gateway__read_book` 等工具，沒有 `mcp-find`、`mcp-add`、`mcp-config-set`。

下面這些出現在清單裡是正常的：

- `edit_book`、`create_book` 等會修改的工具：唯讀時仍會列出，呼叫時才拒絕。
- `code-mode`、`mcp-exec`：gateway 內建，`sbx` 沒有關閉它們的設定。它們只能呼叫這份清單裡的工具，書庫範圍、遮蔽和唯讀都照樣有效；`code-mode` 的程式碼在另一個沒有網路、也沒有掛載電腦資料夾的容器裡執行。用過 `code-mode` 後，清單會多出 `codemode-exec-` 開頭的工具。

### 6.5 工具的實際回傳

```powershell
$events = Get-Content -Encoding utf8 "$config\check.jsonl" | ForEach-Object { $_ | ConvertFrom-Json }
$names = @{}
$events | Where-Object { $_.type -eq 'assistant' } | ForEach-Object { $_.message.content } | Where-Object { $_.type -eq 'tool_use' } | ForEach-Object { $names[$_.id] = $_.name }
$events | Where-Object { $_.type -eq 'user' } | ForEach-Object { $_.message.content } | Where-Object { $_.type -eq 'tool_result' } | ForEach-Object { "## $($names[$_.tool_use_id]) is_error=$([bool]$_.is_error)"; $_.content | ConvertTo-Json -Depth 5 }
```

每一筆的第一行是工具名稱和 `is_error`。可能多一筆 `ToolSearch`，內容是 `tool_reference`，那是 Claude 在載入工具，不用檢查。

| 工具 | 預期 |
|------|------|
| `catalog` | `libraries` 只有使用者選的書庫，一個不多、一個不少 |
| `read_book` | 防窺的地方都是 `>!（已遮蔽）!<`（這裡會顯示成 `\u003e!（已遮蔽）!\u003c`） |
| `tag_book` | `is_error=True`，說明 MCP server 以 `--read-only` 啟動，沒有做任何修改 |

`tag_book` 如果成功了，代表唯讀沒有生效，那份筆記也已經多了 `sandbox-check` 標籤，要一併告訴使用者。

筆記不含防窺時，在回報中寫明「沒有檢查遮蔽」。

## 7. 回報

告訴使用者：

- 開放了哪些書庫、放進沙盒的是哪個專案資料夾、目前是唯讀。
- 6.1～6.5 每一項的實際結果，沒檢查的也要列出來。
- 沙盒裡的 AI 連不到使用者電腦上的服務。
- 之後用 `sbx run --name <沙盒名稱>` 進入沙盒。增減書庫、移除等做法見[平常使用](sandbox.md#平常使用)。
- [使用規則](sandbox.md#使用規則)和[擋不住的事](sandbox.md#擋不住的事)，特別是：AI 讀過的內容仍然可能經由網路傳出去。

**放寬成可編輯**只在使用者主動要求時做，照 [sandbox.md 的步驟](sandbox.md#放寬成可編輯)。先問哪些書庫要能修改，並提醒 AI 的修改會直接寫入檔案，不能復原。

## 8. 移除

先列出要移除的項目給使用者確認，只移除這次建立的。`$config` 裡有書庫清單、Claude 設定、6.4 的檢查紀錄，以及 `vwv-mcp.exe` 產生的搜尋索引（`libraries\`），會一起刪除。順序不能對調，先移除登錄的話，沙盒仍然能繼續讀筆記：

```powershell
sbx rm --force $sandbox
sbx mcp rm --force $server
Remove-Item -Recurse $config
```

確認 `sbx ls`、`sbx mcp ls`、`sbx policy ls` 都沒有這次的項目，`Test-Path $config` 是 `False`。使用者的書庫和專案資料夾不要動。
