param(
  [ValidateSet('devices', 'probe', 'burn', 'eject')]
  [string]$Action = 'probe',
  [string]$JobFile = '',
  [string]$DeviceId = ''
)

$ErrorActionPreference = 'Stop'

# 固定 UTF-8 输出，避免中文在重定向管道里变成乱码。
$utf8 = New-Object System.Text.UTF8Encoding -ArgumentList $false
$script:Out = New-Object System.IO.StreamWriter -ArgumentList ([Console]::OpenStandardOutput()), $utf8
$script:Out.AutoFlush = $true

function Out-Line([string]$text) {
  $script:Out.WriteLine($text)
}

function Out-Log([string]$text) {
  Out-Line ('LOG ' + $text)
}

function Out-Fail([string]$text) {
  Out-Line ('ERROR ' + $text)
  exit 2
}

# Windows 7 自带 Windows PowerShell 2.0，没有 ConvertTo-Json / ConvertFrom-Json
# （两者均为 PowerShell 3.0 新增）。旧版本写 JSON 时不能把对象交给
# JavaScriptSerializer：PS2 会遍历 PSObject 的属性，在 PSParameterizedProperty
# 上报循环引用；改为手工遍历哈希表、数组与标量。读任务 JSON 仍回退到
# .NET 3.5 的 JavaScriptSerializer，并把结果转成普通哈希表供字段访问。
function ConvertTo-JsonString([string]$text) {
  if ($null -eq $text) { $text = '' }
  $builder = New-Object System.Text.StringBuilder
  [void]$builder.Append('"')
  foreach ($ch in $text.ToCharArray()) {
    $code = [int]$ch
    if ($ch -eq '"') { [void]$builder.Append('\"') }
    elseif ($ch -eq '\') { [void]$builder.Append('\\') }
    elseif ($code -eq 8) { [void]$builder.Append('\b') }
    elseif ($code -eq 12) { [void]$builder.Append('\f') }
    elseif ($code -eq 10) { [void]$builder.Append('\n') }
    elseif ($code -eq 13) { [void]$builder.Append('\r') }
    elseif ($code -eq 9) { [void]$builder.Append('\t') }
    elseif ($code -lt 32 -or $code -gt 126) { [void]$builder.Append(('\u{0:x4}' -f $code)) }
    else { [void]$builder.Append($ch) }
  }
  [void]$builder.Append('"')
  return $builder.ToString()
}

function ConvertTo-JsonValue($value) {
  if ($null -eq $value) { return 'null' }
  $base = $value
  try { $base = $value.PSObject.BaseObject } catch { }
  if ($null -eq $base) { return 'null' }
  if ($base -is [string]) { return (ConvertTo-JsonString $base) }
  if ($base -is [bool]) {
    if ($base) { return 'true' }
    return 'false'
  }
  if ($base -is [System.Collections.IDictionary]) {
    $parts = @()
    foreach ($key in $base.Keys) {
      $parts += ((ConvertTo-JsonString ([string]$key)) + ':' + (ConvertTo-JsonValue $base[$key]))
    }
    return ('{' + ($parts -join ',') + '}')
  }
  if ($base -is [System.Collections.IEnumerable]) {
    $parts = @()
    foreach ($item in $base) { $parts += (ConvertTo-JsonValue $item) }
    return ('[' + ($parts -join ',') + ']')
  }
  if ($base -is [int] -or $base -is [long] -or $base -is [int16] -or $base -is [byte] -or
      $base -is [sbyte] -or $base -is [uint16] -or $base -is [uint32] -or $base -is [uint64]) {
    return ([System.Convert]::ToString($base, [System.Globalization.CultureInfo]::InvariantCulture))
  }
  if ($base -is [double] -or $base -is [single] -or $base -is [decimal]) {
    return ([System.Convert]::ToString($base, [System.Globalization.CultureInfo]::InvariantCulture))
  }
  return (ConvertTo-JsonString ([string]$base))
}

function ConvertTo-JsonText($value) {
  if (Get-Command ConvertTo-Json -ErrorAction SilentlyContinue) {
    return ($value | ConvertTo-Json -Depth 8 -Compress)
  }
  return (ConvertTo-JsonValue $value)
}

function ConvertFrom-JsonText([string]$text) {
  if (Get-Command ConvertFrom-Json -ErrorAction SilentlyContinue) {
    return ($text | ConvertFrom-Json)
  }
  Add-Type -AssemblyName System.Web.Extensions
  $serializer = New-Object System.Web.Script.Serialization.JavaScriptSerializer
  try { $serializer.MaxJsonLength = [int]::MaxValue } catch { }
  $decoded = $serializer.DeserializeObject($text)
  # 不依赖 PowerShell 2 对通用字典的点访问适配：任务对象只有顶层字段与
  # 字符串数组，统一转成普通哈希表即可。
  if ($decoded -is [System.Collections.IDictionary]) {
    $result = @{}
    foreach ($key in $decoded.Keys) {
      $result[[string]$key] = $decoded[$key]
    }
    return $result
  }
  return $decoded
}

function Get-ErrorText($err) {
  $message = ''
  try { $message = [string]$err.Exception.Message } catch { $message = [string]$err }
  try {
    if ($err.Exception.InnerException) {
      $message = $message + ' ' + [string]$err.Exception.InnerException.Message
    }
  } catch { }
  try {
    if ($err.Exception.HResult -ne 0) {
      $message = $message + (' (0x{0:X8})' -f $err.Exception.HResult)
    }
  } catch { }
  return ($message -replace '[\r\n]+', ' ')
}

function Get-PhysicalMediaName([int]$type) {
  switch ($type) {
    0 { return '未知媒体' }
    1 { return 'CD-ROM' }
    2 { return 'CD-R' }
    3 { return 'CD-RW' }
    4 { return 'DVD-ROM' }
    5 { return 'DVD-RAM' }
    6 { return 'DVD+RW' }
    7 { return 'DVD+R' }
    8 { return 'DVD+RW DL' }
    9 { return 'DVD+R DL' }
    10 { return 'DVD-R' }
    11 { return 'DVD-RW' }
    12 { return 'DVD-RW DL' }
    13 { return 'DVD-R DL' }
    14 { return 'DVD-ROM DL' }
    15 { return 'HD DVD-R' }
    16 { return 'HD DVD-RW' }
    17 { return 'HD DVD-R DL' }
    18 { return 'HD DVD-RW DL' }
    19 { return 'BD-ROM' }
    20 { return 'BD-R' }
    21 { return 'BD-RE' }
    22 { return 'BD-ROM DL' }
    23 { return 'BD-R DL' }
    24 { return 'BD-RE DL' }
  }
  return '未知媒体'
}

function Get-DriveLetter($recorder, [string]$recorderId, $wmiDrives) {
  try {
    $paths = @($recorder.VolumePathNames)
    if ($paths.Count -gt 0 -and $paths[0]) {
      return ([string]$paths[0]).TrimEnd('\')
    }
  } catch { }

  $normalized = ($recorderId -replace '^\\\\\?\\', '' -replace '#\{.*$', '' -replace '#', '\').ToLowerInvariant()
  foreach ($drive in $wmiDrives) {
    if (([string]$drive.DeviceID).ToLowerInvariant() -eq $normalized) {
      return [string]$drive.Drive
    }
  }

  $product = ([string]$recorder.ProductId).Trim()
  if ($product) {
    foreach ($drive in $wmiDrives) {
      if (([string]$drive.Name).ToUpperInvariant().Contains($product.ToUpperInvariant())) {
        return [string]$drive.Drive
      }
    }
  }
  return ''
}

function Probe-Recorder([string]$recorderId, $wmiDrives) {
  $recorder = New-Object -ComObject IMAPI2.MsftDiscRecorder2
  $recorder.InitializeDiscRecorder($recorderId)
  $format = New-Object -ComObject IMAPI2.MsftDiscFormat2Data
  $format.Recorder = $recorder

  $media = @{
    present        = $false
    supported      = $false
    blank          = $false
    appendable     = $false
    finalized      = $false
    rewritable     = $false
    writeProtected = $false
    physicalType   = 0
    status         = 0
    totalSectors   = 0
    freeSectors    = 0
    mediaType      = '未知媒体'
    label          = ''
    usedBytes      = 0
    error          = ''
    files          = @()
    fs             = ''
  }

  try {
    $media.supported = [bool]$format.IsCurrentMediaSupported($recorder)
  } catch {
    $media.error = Get-ErrorText $_
  }

  if ($media.supported) {
    $media.present = $true
    try { $media.status = [int]$format.CurrentMediaStatus } catch { }
    try { $media.physicalType = [int]$format.CurrentPhysicalMediaType } catch { }
    try { $media.totalSectors = [int64]$format.TotalSectorsOnMedia } catch { }
    try { $media.freeSectors = [int64]$format.FreeSectorsOnMedia } catch { }
    $st = [int]$media.status
    # IMAPI_FORMAT2_DATA_MEDIA_STATE：0x1不支持 0x2空白 0x4交互 0x8写保护
    # 0x10已关闭 0x20覆写(DVD+RW等) 0x40可续刻 0x80随机可写
    $unsupported = (($st -band 0x1) -ne 0)
    $blank = (($st -band 0x2) -ne 0)
    try { if ([bool]$format.MediaPhysicallyBlank) { $blank = $true } } catch { }
    try { if ([bool]$format.MediaHeuristicallyBlank) { $blank = $true } } catch { }
    # 扇区数据是硬依据：有已用扇区就不是空白。
    # 注意 freeSectors=0 不能推翻空白判定：读取失败/介质未就绪时会返回 0，
    # 按整盘已用处理会把空白盘判成非空白且“已用 100%”。
    if ($media.totalSectors -gt 0 -and $media.freeSectors -gt 0 -and $media.freeSectors -lt $media.totalSectors) {
      $blank = $false
    }
    $finalized = (($st -band 0x10) -ne 0)
    $appendable = ((($st -band 0x40) -ne 0) -or (($st -band 0x80) -ne 0))
    # 兜底：非空白、非关闭、非不支持 → 默认按可续刻处理（刚写完未封盘的常见状态）
    if (-not ($blank -or $finalized -or $unsupported)) { $appendable = $true }
    $media.blank = $blank
    $media.appendable = $appendable
    $media.finalized = $finalized
    # 0x20 覆写位（DVD+RW/BD-RE 类）；CD-RW/DVD-RW 由 Rust 端按媒体名补判
    $media.rewritable = (($st -band 0x20) -ne 0)
    $media.writeProtected = ((($st -band 0x8) -ne 0))
    try { if ([int]$format.WriteProtectStatus -eq 2) { $media.writeProtected = $true } } catch { }
    $media.mediaType = Get-PhysicalMediaName $media.physicalType

    if (-not $blank) {
      try {
        $fsi = New-Object -ComObject IMAPI2FS.MsftFileSystemImage
        $sessions = $null
        try { $sessions = $format.MultisessionInterfaces } catch { }
        if ($sessions) { $fsi.MultisessionInterfaces = $sessions }
        $found = [int]$fsi.IdentifyFileSystemsOnDisc($recorder)
        # FsiFileSystems 枚举：0x1=ISO9660 0x2=Joliet 0x4=UDF（不是 0x2/0x4/0x8）
        $fsParts = @()
        if (($found -band 0x1) -ne 0) { $fsParts += 'ISO9660' }
        if (($found -band 0x2) -ne 0) { $fsParts += 'Joliet' }
        if (($found -band 0x4) -ne 0) { $fsParts += 'UDF' }
        $media.fs = ($fsParts -join '+')
        if ($found -ne 0) {
          $fsi.ImportFileSystem() | Out-Null
          $media.label = [string]$fsi.ImportedVolumeName
          $media.usedBytes = [int64]$fsi.UsedBlocks * 2048
          # 枚举根目录已有内容，目录以 / 结尾
          $files = @()
          try {
            foreach ($item in $fsi.Root) {
              $name = [string]$item.Name
              if (-not $name) { continue }
              if ([bool]$item.IsDirectory) { $name = $name + '/' }
              $files += $name
            }
          } catch { }
          $media.files = @($files)
        }
      } catch { }
    }
  }

  return @{
    id       = $recorderId
    vendor   = ([string]$recorder.VendorId).Trim()
    product  = ([string]$recorder.ProductId).Trim()
    revision = ([string]$recorder.ProductRevision).Trim()
    drive    = Get-DriveLetter $recorder $recorderId $wmiDrives
    media    = $media
  }
}

function Invoke-Devices {
  # 只取设备身份和有无盘片：完整媒体探测里的 IdentifyFileSystemsOnDisc /
  # ImportFileSystem 要读盘目录，USB 光驱实测 8 秒以上，留给 probe 异步做，
  # 保证启动时设备列表立即出现。
  $master = New-Object -ComObject IMAPI2.MsftDiscMaster2
  $recorders = @()
  $errors = @()
  foreach ($id in $master) {
    try {
      $recorder = New-Object -ComObject IMAPI2.MsftDiscRecorder2
      $recorder.InitializeDiscRecorder([string]$id)
    } catch {
      $errors += @{ id = [string]$id; message = (Get-ErrorText $_) }
      continue
    }
    try {
      $format = New-Object -ComObject IMAPI2.MsftDiscFormat2Data
      # 只读设备（如手机模拟光驱）在这里抛异常，跳过即可
      $format.Recorder = $recorder
      $present = $false
      try { $present = [bool]$format.IsCurrentMediaSupported($recorder) } catch { }
      $drive = ''
      try {
        $paths = @($recorder.VolumePathNames)
        if ($paths.Count -gt 0 -and $paths[0]) {
          $drive = ([string]$paths[0]).TrimEnd('\')
        }
      } catch { }
      $recorders += @{
        id       = [string]$id
        vendor   = ([string]$recorder.VendorId).Trim()
        product  = ([string]$recorder.ProductId).Trim()
        revision = ([string]$recorder.ProductRevision).Trim()
        drive    = $drive
        media    = @{ present = $present }
      }
    } catch { }
  }
  $payload = @{ recorders = @($recorders); errors = @($errors) }
  Out-Line ('@@XF@@' + (ConvertTo-JsonText $payload))
}

function Invoke-Probe {
  # 不查 WMI（Win32_CDROMDrive）：首次查询实测可达 40+ 秒，会拖死整个扫描。
  # 盘符由 IMAPI 的 VolumePathNames 直接提供，毫秒级返回。
  $wmiDrives = @()
  $master = New-Object -ComObject IMAPI2.MsftDiscMaster2
  $recorders = @()
  $errors = @()
  foreach ($id in $master) {
    try {
      $recorders += Probe-Recorder ([string]$id) $wmiDrives
    } catch {
      $errors += @{ id = [string]$id; message = (Get-ErrorText $_) }
    }
  }
  $payload = @{ recorders = @($recorders); errors = @($errors) }
  Out-Line ('@@XF@@' + (ConvertTo-JsonText $payload))
}

function Invoke-Burn {
  if (-not $JobFile) { Out-Fail '缺少任务文件' }
  # Get-Content -Raw 也是 PowerShell 3.0 才有的参数，改用 .NET 读取。
  $job = ConvertFrom-JsonText ([System.IO.File]::ReadAllText($JobFile, [System.Text.Encoding]::UTF8))

  $recorder = New-Object -ComObject IMAPI2.MsftDiscRecorder2
  $recorder.InitializeDiscRecorder([string]$job.deviceId)
  $format = New-Object -ComObject IMAPI2.MsftDiscFormat2Data
  try {
    $format.Recorder = $recorder
  } catch {
    Out-Fail ('无法访问刻录机，请确认光盘已放入且设备未被占用：' + (Get-ErrorText $_))
  }
  $format.ClientName = 'Fuly Burner'

  $recorderOk = $true
  try { $recorderOk = [bool]$format.IsRecorderSupported($recorder) } catch { }

  $mediaOk = $false
  try { $mediaOk = [bool]$format.IsCurrentMediaSupported($recorder) } catch { $mediaOk = $false }

  if (-not $mediaOk) {
    Out-Fail '光驱中未检测到可刻录光盘，请放入空白光盘或可续刻光盘'
  }
  if (-not $recorderOk) {
    Out-Fail '当前刻录机不受 IMAPI2 支持'
  }

  $status = 0
  try { $status = [int]$format.CurrentMediaStatus } catch { }
  $totalSectors = [int64]0
  $freeSectors = [int64]0
  try { $totalSectors = [int64]$format.TotalSectorsOnMedia } catch { }
  try { $freeSectors = [int64]$format.FreeSectorsOnMedia } catch { }
  $st = [int]$status
  # 与 probe 相同：IMAPI_FORMAT2_DATA_MEDIA_STATE 正确位定义 + 扇区兜底
  # （freeSectors=0 是读取失败，不能当“整盘已用”推翻空白判定）
  $unsupported = (($st -band 0x1) -ne 0)
  $blank = (($st -band 0x2) -ne 0)
  try { if ([bool]$format.MediaPhysicallyBlank) { $blank = $true } } catch { }
  try { if ([bool]$format.MediaHeuristicallyBlank) { $blank = $true } } catch { }
  if ($totalSectors -gt 0 -and $freeSectors -gt 0 -and $freeSectors -lt $totalSectors) {
    $blank = $false
  }
  $finalized = (($st -band 0x10) -ne 0)
  $appendable = ((($st -band 0x40) -ne 0) -or (($st -band 0x80) -ne 0))
  if (-not ($blank -or $finalized -or $unsupported)) { $appendable = $true }
  $rewritable = (($st -band 0x20) -ne 0)

  $physicalType = 0
  try { $physicalType = [int]$format.CurrentPhysicalMediaType } catch { }
  $mediaName = Get-PhysicalMediaName $physicalType
  $stateText = if ($blank) { '空白' } elseif ($finalized) { '已关闭' } elseif ($appendable) { '可续刻' } else { '已有数据' }
  Out-Log ("检测到光盘：{0}（{1}）" -f $mediaName, $stateText)

  # 续刻前确认能定位上次会话
  $msFound = $false
  try {
    $ms = $format.MultisessionInterfaces
    if ($ms -and @($ms).Count -gt 0) { $msFound = $true }
  } catch { }
  if ([bool]$job.append) {
    if (-not $blank) {
      if ($finalized) { Out-Fail '光盘已关闭，无法继续写入。请更换可续刻的光盘' }
      if ($unsupported) { Out-Fail '光盘类型不受支持，无法续刻' }
      if (-not $msFound) { Out-Fail '无法定位上次会话，这张盘不能续刻。请更换空白光盘' }
    }
  } else {
    if (-not $blank) {
      if (-not $rewritable) {
        Out-Fail '光盘已有数据且不可擦写。请勾选“续刻”，或更换空白光盘'
      }
      Out-Log '正在擦除可重写光盘…'
      try {
        $eraser = New-Object -ComObject IMAPI2.MsftDiscFormat2Erase
        $eraser.Recorder = $recorder
        $eraser.ClientName = 'Fuly Burner'
        $eraser.FullErase = $false
        try {
          $eraser.EraseMedia()
        } catch {
          $eraser.FullErase = $true
          $eraser.EraseMedia()
        }
      } catch {
        Out-Fail ('擦除光盘失败：' + (Get-ErrorText $_))
      }
      Start-Sleep -Milliseconds 800
      $blank = $true
      Out-Log '光盘已擦除'
    }
  }

  $fsi = New-Object -ComObject IMAPI2FS.MsftFileSystemImage
  $defaultsOk = $false
  if ($physicalType -gt 0) {
    try {
      $fsi.ChooseImageDefaultsForMediaType($physicalType)
      $defaultsOk = $true
    } catch { }
  }
  if (-not $defaultsOk) {
    try {
      $fsi.ChooseImageDefaults($recorder)
      $defaultsOk = $true
    } catch { }
  }
  if (-not $defaultsOk) {
    try { $fsi.ChooseImageDefaultsForMediaType(10) } catch { }
  }

  $flags = 0
  if ([bool]$job.iso9660) { $flags = $flags -bor 1 }
  if ([bool]$job.joliet) { $flags = $flags -bor 2 }
  if ([bool]$job.udf) { $flags = $flags -bor 4 }
  # CD 介质不使用 UDF，保持与 Windows 资源管理器一致。
  if ($physicalType -ge 1 -and $physicalType -le 3) { $flags = $flags -band (-bnot 4) }
  if ($flags -eq 0) { $flags = 3 }
  $fsi.FileSystemsToCreate = $flags

  $label = [string]$job.label
  if ($label.Trim().Length -gt 0) {
    $isoLabel = $label.ToUpperInvariant()
    $isoLabel = [regex]::Replace($isoLabel, '[^A-Z0-9_-]', '_')
    $isoLabel = $isoLabel.Trim('_')
    while ($isoLabel.Contains('__')) { $isoLabel = $isoLabel.Replace('__', '_') }
    if ($isoLabel.Length -eq 0) { $isoLabel = 'FULY_DISC' }
    if ($isoLabel.Length -gt 32) { $isoLabel = $isoLabel.Substring(0, 32) }
    try {
      $fsi.VolumeName = $label
    } catch {
      try { $fsi.VolumeName = $isoLabel } catch { }
    }
  }

  if (-not $blank) {
    try {
      $sessions = $format.MultisessionInterfaces
      if ($sessions) { $fsi.MultisessionInterfaces = $sessions }
      $fsi.ImportFileSystem() | Out-Null
      Out-Log '已导入原有内容'
    } catch {
      Out-Fail ('导入光盘原有会话失败：' + (Get-ErrorText $_))
    }
    # 用户删掉的原有文件：从新会话目录里移除
    $hideList = @()
    try { $hideList = @($job.hide) } catch { }
    foreach ($name in $hideList) {
      if (-not $name) { continue }
      # 目录在列表里带结尾斜杠，IMAPI 的 RemoveFile/RemoveDirectory 不接受
      $clean = ([string]$name).TrimEnd('/')
      if (-not $clean) { continue }
      $removed = $false
      try {
        $fsi.Root.RemoveFile($clean)
        $removed = $true
      } catch {
        try {
          $fsi.Root.RemoveDirectory($clean)
          $removed = $true
        } catch { }
      }
      if ($removed) {
        Out-Log ("已移除原有内容：{0}" -f $clean)
      } else {
        Out-Log ("未能移除原有内容：{0}（会继续保留）" -f $clean)
      }
    }
  }

  $stageDir = [string]$job.stageDir
  if (-not $stageDir -or -not (Test-Path -LiteralPath $stageDir -PathType Container)) {
    Out-Fail '准备目录不存在，无法刻录'
  }
  $root = $fsi.Root
  if (-not $root) { Out-Fail '无法初始化光盘文件系统' }
  try {
    # false：把准备目录里的内容直接放到光盘根目录，不额外包一层文件夹。
    $root.AddTree($stageDir, $false)
    Out-Log '已加入待刻录内容'
  } catch {
    Out-Fail ('加入刻录内容失败（续刻时可能存在同名文件）：' + (Get-ErrorText $_))
  }

  try { $fsi.SetMaxMediaBlocksFromDevice($recorder) } catch { }
  # FreeSectors 读取失败返回 0 时不能清零 FreeMediaBlocks，否则生成镜像必然报“超出容量”
  try {
    $free = [int64]$format.FreeSectorsOnMedia
    if ($free -gt 0) { $fsi.FreeMediaBlocks = $free }
  } catch { }

  if ([bool]$job.closeDisc) {
    try { $format.ForceMediaToBeClosed = $true } catch { }
  }

  $speed = 0
  try { $speed = [int]$job.speed } catch { }
  if ($speed -gt 0) {
    try {
      $format.SetWriteSpeed($speed, $false)
      Out-Log ("已请求刻录速度：{0}x" -f $speed)
    } catch {
      Out-Log '设置刻录速度失败，将使用自动速度'
    }
  }

  Out-Log '正在生成文件系统镜像…'
  Out-Line 'PROGRESS 8'
  $result = $null
  try { $result = $fsi.CreateResultImage() } catch {
    Out-Fail ('生成镜像失败：' + (Get-ErrorText $_))
  }
  if (-not $result) { Out-Fail '生成镜像失败' }

  Out-Log '开始写入光盘，请勿关闭程序或弹出光盘…'
  Out-Line 'PROGRESS 15'
  try {
    $format.Write($result.ImageStream)
  } catch {
    Out-Fail ('写入光盘失败：' + (Get-ErrorText $_))
  }
  Out-Line 'PROGRESS 98'
  Out-Log '写入完成'

  if ([bool]$job.eject) {
    try {
      $recorder.EjectMedia()
      Out-Log '光盘已弹出'
    } catch {
      Out-Log '无法自动弹出光盘，请手动弹出'
    }
  }
}

function Invoke-Eject([string]$recorderId) {
  if (-not $recorderId) { Out-Fail '缺少刻录机 ID' }
  $recorder = New-Object -ComObject IMAPI2.MsftDiscRecorder2
  $recorder.InitializeDiscRecorder($recorderId)
  try {
    $recorder.EjectMedia()
  } catch {
    Out-Fail ('弹出光盘失败：' + (Get-ErrorText $_))
  }
  Out-Log '光盘已弹出'
}

try {
  switch ($Action) {
    'devices' { Invoke-Devices }
    'probe' { Invoke-Probe }
    'burn' { Invoke-Burn }
    'eject' { Invoke-Eject $DeviceId }
    default { Out-Fail ('未知操作：' + $Action) }
  }
  exit 0
} catch {
  Out-Line ('ERROR ' + (Get-ErrorText $_))
  exit 2
}
