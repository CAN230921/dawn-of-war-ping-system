param([Parameter(Mandatory)][string] $Executable)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type @'
using System;
using System.Runtime.InteropServices;

public static class OverlaySmoke {
    [StructLayout(LayoutKind.Sequential)]
    public struct Point { public int X, Y; }
    [StructLayout(LayoutKind.Sequential)]
    public struct Rect { public int Left, Top, Right, Bottom; }

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    private static extern IntPtr FindWindow(string className, string title);
    public static IntPtr FindOverlayWindow() {
        return FindWindow(null, "DOW4 Tactical Overlay");
    }
    [DllImport("user32.dll")]
    public static extern bool PostMessageW(IntPtr window, uint message, IntPtr wParam, IntPtr lParam);
    [DllImport("user32.dll")]
    public static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll")]
    public static extern bool GetWindowRect(IntPtr window, out Rect bounds);
    [DllImport("user32.dll")]
    public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")]
    public static extern int GetWindowLongW(IntPtr window, int index);
    [DllImport("user32.dll")]
    public static extern IntPtr WindowFromPoint(Point point);
    [DllImport("user32.dll")]
    public static extern IntPtr GetAncestor(IntPtr window, uint flags);
    [DllImport("user32.dll")]
    public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
    [DllImport("user32.dll")]
    public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")]
    public static extern void mouse_event(uint flags, uint x, uint y, uint data, UIntPtr extra);

    public static void ClickThroughTo(IntPtr main, int x, int y) {
        var point = new Point { X = x, Y = y };
        if (GetAncestor(WindowFromPoint(point), 2) != main)
            throw new InvalidOperationException("Hit testing did not reach the main window.");
        if (!SetCursorPos(x, y))
            throw new InvalidOperationException("Cannot move the cursor on the test desktop.");
        mouse_event(0x0002, 0, 0, 0, UIntPtr.Zero);
        mouse_event(0x0004, 0, 0, 0, UIntPtr.Zero);
    }
}
'@

function Wait-Until($Probe, $Description) {
    $deadline = [DateTime]::UtcNow.AddSeconds(30)
    do {
        $result = & $Probe
        if ($result) { return $result }
        Start-Sleep -Milliseconds 150
    } while ([DateTime]::UtcNow -lt $deadline)
    throw "Timed out waiting for $Description"
}

function Find-OverlayButton($Name) {
    $condition = [Windows.Automation.PropertyCondition]::new(
        [Windows.Automation.AutomationElement]::NameProperty, $Name
    )
    Wait-Until {
        $element = $mainElement.FindFirst([Windows.Automation.TreeScope]::Descendants, $condition)
        if ($element -and $element.Current.IsEnabled) { $element }
    } "enabled button: $Name"
}

function Click-Button($Button, [IntPtr] $CoveringWindow = [IntPtr]::Zero) {
    $rect = $Button.Current.BoundingRectangle
    $x = [int] ($rect.Left + $rect.Width / 2)
    $y = [int] ($rect.Top + $rect.Height / 2)
    if ($CoveringWindow -ne [IntPtr]::Zero) {
        $bounds = New-Object 'OverlaySmoke+Rect'
        if (![OverlaySmoke]::GetWindowRect($CoveringWindow, [ref] $bounds) -or
            $x -lt $bounds.Left -or $x -ge $bounds.Right -or
            $y -lt $bounds.Top -or $y -ge $bounds.Bottom) {
            throw 'The overlay does not cover the test click'
        }
    }
    [OverlaySmoke]::ClickThroughTo($main, $x, $y)
}

$previousDpiContext = [OverlaySmoke]::SetThreadDpiAwarenessContext([IntPtr](-4))
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--force-renderer-accessibility'
$app = Start-Process -FilePath (Resolve-Path $Executable) -PassThru
try {
    $main = Wait-Until {
        $app.Refresh()
        if ($app.HasExited) { throw 'Desktop app exited before showing its main window' }
        if ($app.MainWindowHandle -ne [IntPtr]::Zero) { $app.MainWindowHandle }
    } 'main window'
    $mainElement = [Windows.Automation.AutomationElement]::FromHandle($main)

    foreach ($cycle in 1..2) {
        Click-Button (Find-OverlayButton '开启悬浮窗')
        $closeButton = Find-OverlayButton '悬浮窗已开启'
        $overlay = [OverlaySmoke]::FindOverlayWindow()
        if ($overlay -eq [IntPtr]::Zero -or ![OverlaySmoke]::IsWindowVisible($overlay)) {
            throw 'The overlay did not become visible'
        }
        # WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TRANSPARENT
        $required = 0x08080020
        $style = [OverlaySmoke]::GetWindowLongW($overlay, -20)
        if (($style -band $required) -ne $required) {
            throw ("The overlay window styles were 0x{0:X8}, expected 0x{1:X8}" -f $style, $required)
        }
        if ([OverlaySmoke]::GetForegroundWindow() -eq $overlay) {
            throw 'The overlay became the foreground window'
        }

        Click-Button $closeButton $overlay
        $null = Wait-Until {
            [OverlaySmoke]::FindOverlayWindow() -eq [IntPtr]::Zero
        } 'overlay destruction after clicking through it'
        Write-Host "Overlay click-through cycle $cycle passed"
    }

    Click-Button (Find-OverlayButton '开启悬浮窗')
    $null = Find-OverlayButton '悬浮窗已开启'
    if (![OverlaySmoke]::PostMessageW($main, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero) -or !$app.WaitForExit(10000)) {
        throw 'The app did not exit when its main window closed with the overlay open'
    }
    Write-Host 'Closing the main window also closed the overlay'
} finally {
    if (!$app.HasExited) { Stop-Process -Id $app.Id -Force }
    if ($previousDpiContext -ne [IntPtr]::Zero) {
        $null = [OverlaySmoke]::SetThreadDpiAwarenessContext($previousDpiContext)
    }
}
