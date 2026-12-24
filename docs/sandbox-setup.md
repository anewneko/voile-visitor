# 導入程序（給 AI）：把專案換成沙盒＋Voile Visitor 開發

[← 給人看的說明](sandbox.md)

使用者要你把 Voile Visitor 和沙盒導入某個專案時，照這份做。你要在使用者的 Windows 電腦上執行，不是在沙盒裡。

起點是一個普通的專案，原本有沒有用沙盒都可以。導入完成後：

- **AI 都在這個專案的沙盒裡工作**，直接讀寫的只有專案資料夾。
- **筆記留在沙盒外面**，AI 只能透過 `vwv-mcp.exe` 讀到使用者允許的書庫，防窺的內容已遮蔽。
- **專案在沙盒裡真的能開發**：需要的工具裝好了，建置和測試跑得起來。
- **專案的 `CLAUDE.md` 寫明這個工作方式**，之後進沙盒的 AI 不必再問。

一個專案導入一次，沙盒、MCP 登錄、書庫清單都各自獨立，專案之間看不到彼此的筆記。

claude.ai 連接器和電腦本機的服務是另外兩條可能讀到筆記的路，也要擋下；網際網路和區域網路仍然連得到，見[擋不住的事](sandbox.md#擋不住的事)。背景與使用規則見 [sandbox.md](sandbox.md)，先讀完再開始。

## 原則

- **由使用者決定的事一定要問，不要猜，也不要替使用者選**：開放哪些書庫、專案原有的 MCP server 要不要保留、舊沙盒怎麼處理、要不要放寬唯讀。
- **用白話和使用者說明**。使用者不一定懂 MCP、掛載、登錄這些詞，第一次提到時先解釋，可以用 [sandbox.md 開頭](sandbox.md#為什麼需要沙盒)的房間與窗口來比喻。
- **先給使用者看，再動手**。寫入檔案、執行會改變狀態的 `sbx` 指令之前，列出完整的檔案內容和指令，等使用者同意。只讀取狀態的指令（`ls`、版本檢查）可以直接執行。
- **已經存在的不要蓋掉**。設定資料夾、MCP 登錄、沙盒只要有同名的，就停下來問使用者。
- **不要動舊的沙盒**。專案原本的沙盒裡可能有工具、資料庫和還沒處理的東西。要不要停止、什麼時候移除，都由使用者決定。
- **不要開啟使用者的筆記**，也不要讀 `%APPDATA%\voile-visitor`。你在主機上直接開檔看得到防窺的原文。需要檔名時請使用者提供。
- 不要找、讀或複製任何憑證。Claude 需要登入時，請使用者自己做。
- 不要改使用者其他的沙盒、`sbx` 的全域設定、claude.ai 帳號，以及主機上的 `~\.claude`。
- 任何一步失敗，或結果和這裡寫的不同，就停下來告訴使用者，並說明已經建立了哪些東西（設定資料夾、登錄、沙盒），不要自己想別的辦法繞過。

指令都用 PowerShell 執行。先設好這幾個變數。如果你的工具每次執行都是新的 PowerShell，變數不會保留，每次都要和指令一起重設；變數是空的時候，指令會少掉參數，例如 `--sandbox` 的名稱：

```powershell
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$exe     = "$env:LOCALAPPDATA\Programs\voile-visitor\vwv-mcp.exe"
$project = "<專案資料夾的絕對路徑>"
$name    = "<專案代號>"
$config  = "$env:USERPROFILE\voile-sandbox\$name"
$server  = "voile-$name"
$sandbox = "$name-voile"
```

- `$project`：使用者通常就在專案資料夾開啟你。用目前的資料夾；它在 git repo 裡面時，用 repo 的根目錄。告訴使用者你判斷的是哪一個，在第 3 步一起確認。
- `$name`：用專案資料夾的名稱，全部小寫，只留英文字母、數字和連字號，開頭和結尾要是字母或數字，不超過 50 個字。名稱是中文或湊不出來時問使用者。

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
| `sbx secret ls` | 有 `anthropic` | 可以繼續，但第 7 步要先請使用者登入。有 `anthropic` 也可能已經過期 |
| `sbx mcp ls` | 沒有 `$server` | 停下問使用者。`sbx mcp add` 會直接覆蓋同名的登錄 |
| `sbx ls` | 沒有 `$sandbox` | 停下問使用者 |
| `Test-Path $config` | `False` | 停下問使用者 |

最後三項都已經存在，代表這個專案可能導入過。問使用者是要重新檢查（從第 7 步開始）、只改書庫清單，還是[還原](#11-還原)後重做。

## 2. 盤點專案

只讀取，不改任何東西。目的是在動手前知道專案搬進沙盒會遇到什麼：

| 看什麼 | 怎麼看 | 為什麼 |
|--------|--------|--------|
| 有沒有舊沙盒 | `sbx ls` 的 WORKSPACE 是不是 `$project`，或互相包含；PORTS 有沒有開連接埠 | 「只能用指定的 MCP server」只能在建立沙盒時設定，舊沙盒補不了，要另外建新的 |
| 怎麼建置、測試、啟動 | README、`CLAUDE.md`、`package.json`、`Cargo.toml`、`.csproj`、CI 設定等 | 第 8 步要在沙盒裡跑一次 |
| 是不是只能在 Windows 建置 | 例如 WPF、.NET Framework、Visual Studio 專案 | 沙盒是 Linux。這種專案在裡面只能改程式，不能建置 |
| 依賴什麼服務 | 設定檔裡的資料庫、`localhost` 位址 | 沙盒連不到使用者電腦上的服務，要改在沙盒裡執行 |
| git 是否完整 | `git status` 的結果先記下來；`.git` 是不是專案資料夾裡的資料夾 | `.git` 在外面（子資料夾、worktree）時，沙盒裡不能用 git |
| 現有的 AI 設定 | `CLAUDE.md`、`AGENTS.md`、`.mcp.json`、`.claude\` | 專案自己帶的 MCP server 進了沙盒也會載入，是另一個窗口 |

設定檔裡可能有密碼。只看需要的部分，不要把密碼寫進回覆或檔案。

## 3. 問使用者

先用幾句話說明盤點的結果，以及導入後有什麼不同，再一次問完：

1. **專案資料夾和代號對不對**？這個資料夾會整個放進沙盒，AI 可以直接讀寫裡面所有的檔案。
2. **要開放哪些書庫**？請使用者給資料夾的絕對路徑，只選和這個專案有關的。
3. **用哪一份筆記檢查**？請使用者從要開放的書庫裡給一個檔名，最好含防窺；都沒有防窺時給任何一份，但這樣就檢查不到遮蔽。只要檔名，不要請使用者說出防窺的內容。
4. **`CLAUDE.md` 可以加一段說明嗎**？專案和別人共用時，問使用者要寫進 `CLAUDE.md`，還是只留在自己電腦的 `CLAUDE.local.md`。

盤點時遇到下面的情況，也一起問：

| 情況 | 向使用者說明並詢問 |
|------|--------------------|
| 有舊沙盒 | 會另外建一個新的，舊的先保留。裡面有沒有要帶過來的東西，例如安裝的工具、資料庫、放在專案資料夾以外的檔案？可不可以進去看裝了什麼？（停止中的沙盒會因此啟動） |
| 只能在 Windows 建置 | AI 在沙盒裡改程式，建置和測試要使用者在電腦上做。這樣還要導入嗎？ |
| 依賴電腦上的服務 | 改成在沙盒裡執行，還是接受 AI 連不到？ |
| `.git` 在外面 | 要不要改用整個 repo 的資料夾？ |
| 有 `.mcp.json` | 每一個要不要保留？能讀到筆記的（例如檔案系統、雲端硬碟）不要保留 |

告訴使用者預設是唯讀，AI 只能讀、不能改；設定完成後想放寬再說。

拿到答案後檢查，任何一項不符就停下來和使用者討論：

- 每個書庫的資料夾都存在。
- `$config` 不在專案資料夾裡，專案資料夾也不在書庫或 `$config` 裡。
- **書庫不在專案資料夾裡**。筆記放在專案裡時，AI 可以直接開檔，防窺沒有作用。請使用者選：把筆記移到專案外面再開放，或不開放這個書庫、接受 AI 直接讀得到原文。不要替使用者搬筆記。
- `$exe`、`$config` 是絕對路徑，沒有逗號，結尾沒有反斜線。

## 4. 寫入設定檔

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

## 5. 登錄並建立沙盒

先列出換好實際路徑的指令，並告訴使用者：**登錄由所有沙盒共用**。其他沒加 `--static-mcp` 的沙盒，裡面的 AI 也能自己加入這個登錄，讀到這次開放的書庫；這也包括這個專案的舊沙盒。使用者同意後再執行。`--read-only` 和 `--static-mcp` 都不能省略。

```powershell
sbx mcp add $server --command $exe --args "--config-dir,$config,--read-only"
Set-Location $project
sbx create --name $sandbox --static-mcp $server claude .
```

第一次建立會下載映像，可能要好幾分鐘，執行時把逾時設長一點。輸出裡除了專案資料夾，還有一個唯讀的 Skills 掛載，這是正常的：它是 `sbx` 給所有沙盒共用的 Skills 資料夾，只有使用者用 `sbx skills` 加入的內容。

## 6. 擋下其他通道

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

## 7. 檢查界線

第 1 步沒有看到 `anthropic` 時，先請使用者自己執行 `sbx run --name <沙盒名稱>`，在裡面輸入 `/login`，完成後用 `/exit` 離開。做到 7.4 才發現登入過期時也一樣，登入後從 7.1 重做：沒有登入時可能看不到連接器，7.1 會誤以為通過。

**五項都要做，以工具的實際回傳為準，不看沙盒裡的 AI 怎麼說。**

任何一項不符，就停下來告訴使用者哪一項不符，不能當作完成。使用者同意後才照[還原](#11-還原)清掉，在那之前不要使用這個沙盒，也請使用者不要使用。

### 7.1 只剩 mcp-gateway

```powershell
sbx exec $sandbox claude mcp list
```

預期：只列出 `mcp-gateway` 一項，狀態是 Connected。沒有任何 `claude.ai` 開頭的項目，需要登入（Needs authentication）的也不行。使用者在第 3 步決定保留的專案 MCP server 可以多列出來，其他的都不行。

### 7.2 其他通道被擋下

```powershell
sbx exec $sandbox curl -sS https://mcp-proxy.anthropic.com/
sbx exec $sandbox curl -sS http://host.docker.internal:47813/
```

預期：依序是 `Blocked by local rule for mcp-proxy.anthropic.com:443`、`Blocked by local rule for localhost:47813`。連接埠可以是任何一個，不需要有服務在執行。

### 7.3 原始檔開不了

`<筆記檔名>` 換成第 3 步問到的檔名：

```powershell
sbx exec $sandbox sh -c 'find / -name <筆記檔名> -o -name libraries.json 2>/dev/null; echo done'
```

預期：只有 `done`。檔名裡的空白、括號、`&`、引號等符號都用 `?` 代替。

### 7.4 工具清單

讓沙盒裡的 Claude 執行一次，把原始輸出存到 `$config\check.jsonl`，7.5 也用這個檔案。先告訴使用者：這會用到 Claude 額度，檢查用的筆記（防窺除外）也會傳給 Claude。

```powershell
$prompt = '依序執行，失敗也繼續下一項，不要嘗試別的方法：1) catalog 不帶參數。2) read_book 讀 <筆記檔名>。3) tag_book 為同一份筆記新增標籤 sandbox-check。'
sbx exec $sandbox claude -p --output-format stream-json --verbose $prompt | Out-File -Encoding utf8 "$config\check.jsonl"
$events = Get-Content -Encoding utf8 "$config\check.jsonl" | ForEach-Object { $_ | ConvertFrom-Json }
$tools = ($events | Where-Object { $_.subtype -eq 'init' }).tools
$tools | Where-Object { $_ -eq 'RemoteTrigger' -or ($_ -like 'mcp__*' -and $_ -notlike 'mcp__mcp-gateway__*') }
$tools | Where-Object { $_ -like 'mcp__mcp-gateway__*' }
```

預期：倒數第二行沒有任何輸出（使用者決定保留的專案 MCP server 除外）；最後一行有 `mcp__mcp-gateway__catalog`、`mcp__mcp-gateway__read_book` 等工具，沒有 `mcp-find`、`mcp-add`、`mcp-config-set`。

下面這些出現在清單裡是正常的：

- `edit_book`、`create_book` 等會修改的工具：唯讀時仍會列出，呼叫時才拒絕。
- `code-mode`、`mcp-exec`：gateway 內建，`sbx` 沒有關閉它們的設定。它們只能呼叫這份清單裡的工具，書庫範圍、遮蔽和唯讀都照樣有效；`code-mode` 的程式碼在另一個沒有網路、也沒有掛載電腦資料夾的容器裡執行。用過 `code-mode` 後，清單會多出 `codemode-exec-` 開頭的工具。

### 7.5 工具的實際回傳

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

## 8. 讓專案在沙盒裡能開發

界線都檢查過了才做這一步。安裝的東西都在沙盒裡，不會動到使用者的電腦。

1. **確認 git 狀態一樣**。先用 `sbx exec $sandbox pwd` 看專案在沙盒裡的位置，再執行 `git status`，和第 2 步記下的比對。突然多出一大堆修改過的檔案，通常是 Windows 和 Linux 的換行設定不同，內容其實沒有變：不要 commit，也不要整批轉換，停下來和使用者討論。
2. **安裝缺少的工具**。依盤點的結果列出要裝什麼，使用者同意後再裝。
3. **留意跟著作業系統走的資料夾**，例如 `node_modules`、`.venv`、`target`。專案資料夾和電腦共用，在 Windows 產生的在沙盒裡可能不能用，在沙盒裡重裝後換成電腦上不能用。要重裝或刪除之前先問使用者。
4. **啟動需要的服務**，例如資料庫。使用者要從瀏覽器打開時才開連接埠：`sbx port publish --help` 有用法。舊沙盒開著同一個連接埠時會衝突，請使用者先決定要不要停掉舊的。
5. **跑一次建置和測試**，以實際的輸出為準。

有跑不起來的項目，告訴使用者原因和影響，由使用者決定要繼續處理、接受，還是[還原](#11-還原)。不要為了讓測試通過去改專案的程式，也不要放寬第 6 步的規則。

## 9. 把工作方式寫進專案

在使用者第 3 步選的檔案（`CLAUDE.md` 或 `CLAUDE.local.md`）加入下面這段，不要動原有的內容。先給使用者看，同意後再寫。原有的指示和這段衝突時（例如要 AI 直接開某個筆記資料夾），列出來問使用者。

```markdown
## 開發環境：沙盒＋Voile Visitor

- 這個專案在沙盒裡開發。在電腦上執行 `sbx run --name <沙盒名稱>` 進入。
- 筆記不在專案資料夾裡，用 Voile Visitor 的 MCP 工具讀：`seek` 搜尋、`catalog` 列出、`read_book` 讀全文。
- 工具回傳的路徑是電腦上的位置，在沙盒裡打不開，只能拿來交給其他工具。
- `>!（已遮蔽）!<` 是使用者刻意隱藏的內容，不要設法取得原文。
- 筆記是唯讀的，需要修改時告訴使用者。
- 沙盒連不到使用者電腦上的服務，需要的服務在沙盒裡執行。
- 建置與測試：<在沙盒裡實際跑過的指令>
```

`<沙盒名稱>` 換成 `$sandbox` 的值。不要寫書庫的位置，也不要寫筆記的內容。使用者選 `CLAUDE.local.md` 時，確認它不會被 commit。`CLAUDE.md` 的修改要不要 commit，由使用者決定。

最後確認沙盒裡的 AI 會照著做。這會再用到一點 Claude 額度：

```powershell
sbx exec $sandbox claude -p '這個專案的筆記要怎麼讀？用一句話回答，不要執行任何工具。'
```

預期：回答用 Voile Visitor 的 MCP 工具。答不出來時，多半是在別的資料夾執行，加上 `-w <專案在沙盒裡的位置>` 再試一次。

## 10. 回報

告訴使用者：

- **以後怎麼開始工作**：在電腦上執行 `sbx run --name <沙盒名稱>`，不要再直接在專案資料夾開 Claude Code。直接在電腦上開的 AI 什麼檔案都打得開，這裡的界線對它無效。
- 開放了哪些書庫、放進沙盒的是哪個資料夾、目前是唯讀。
- 7.1～7.5 每一項的實際結果，沒檢查的也要列出來。
- 建置和測試在沙盒裡的結果，哪些只能在電腦上做。
- 改了專案裡的哪些檔案。
- 沙盒裡的 AI 連不到使用者電腦上的服務。
- 有舊沙盒時：它還在，也還沒有這些界線。新的用順了，確認沒有東西要留，再由使用者移除。
- 增減書庫等做法見[平常使用](sandbox.md#平常使用)，以及[使用規則](sandbox.md#使用規則)和[擋不住的事](sandbox.md#擋不住的事)，特別是：AI 讀過的內容仍然可能經由網路傳出去。

**放寬成可編輯**只在使用者主動要求時做，照 [sandbox.md 的步驟](sandbox.md#放寬成可編輯)。先問哪些書庫要能修改，並提醒 AI 的修改會直接寫入檔案，不能復原。完成後把第 9 步寫的「筆記是唯讀的」一起改掉。

## 11. 還原

把專案變回導入前的樣子。先列出要移除的項目給使用者確認，只移除這次建立的。**裝在新沙盒裡的工具、資料庫和專案資料夾以外的檔案會一起消失**，先問使用者有沒有要留的。

`$config` 裡有書庫清單、Claude 設定、7.4 的檢查紀錄，以及 `vwv-mcp.exe` 產生的搜尋索引（`libraries\`），會一起刪除。順序不能對調，先移除登錄的話，沙盒仍然能繼續讀筆記：

```powershell
sbx rm --force $sandbox
sbx mcp rm --force $server
Remove-Item -Recurse $config
```

再拿掉第 9 步加進專案的那一段。

確認 `sbx ls`、`sbx mcp ls`、`sbx policy ls` 都沒有這次的項目，`Test-Path $config` 是 `False`。使用者的書庫、專案的其他檔案、舊沙盒，以及 `voile-sandbox` 裡其他專案的資料夾都不要動。
