// Writes down every window that becomes visible, and who opened it. For the
// check in CI and for looking into it on a computer. Windows PowerShell only
// knows C# 5, so no newer syntax:
//   Add-Type -Path scripts\windows\watch.cs; [Watch]::Start(); ...; [Watch]::Stop()
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;

public class Shown
{
    public DateTime Time;
    /// Milliseconds until it was gone, or -1.
    public long Lasted = -1;
    public string Kind;
    public string Title;
    public string Program;
    public string Chain;
    public string State;
    public bool IsConsole;
    internal long Since;
}

public class Started
{
    public DateTime Time;
    public uint Id;
    public uint Parent;
    public string Name;
    public string Line;
}

public static class Watch
{
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    public struct Entry
    {
        public uint Size, Usage, Id;
        public IntPtr Heap;
        public uint Module, Threads, Parent;
        public int Priority;
        public uint Flags;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 260)] public string File;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct Text { public ushort Length, Most; public IntPtr Buffer; }

    delegate bool Visit(IntPtr window, IntPtr more);

    [DllImport("user32")] static extern bool EnumWindows(Visit visit, IntPtr more);
    [DllImport("user32")] static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32")] static extern bool IsIconic(IntPtr window);
    [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint id);
    [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr window, StringBuilder text, int most);
    [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr window, StringBuilder text, int most);
    [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr FindWindow(string kind, string title);
    [DllImport("user32")] static extern IntPtr GetDlgItem(IntPtr window, int id);
    [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr SendMessageW(IntPtr window, uint what, IntPtr size, StringBuilder text);
    [DllImport("user32")] static extern bool PostMessage(IntPtr window, uint what, IntPtr one, IntPtr two);
    [DllImport("dwmapi")] static extern int DwmGetWindowAttribute(IntPtr window, int which, out int value, int size);
    [DllImport("kernel32")] static extern IntPtr CreateToolhelp32Snapshot(uint what, uint id);
    [DllImport("kernel32", CharSet = CharSet.Unicode)] static extern bool Process32FirstW(IntPtr list, ref Entry entry);
    [DllImport("kernel32", CharSet = CharSet.Unicode)] static extern bool Process32NextW(IntPtr list, ref Entry entry);
    [DllImport("kernel32")] static extern IntPtr OpenProcess(uint access, bool inherit, uint id);
    [DllImport("kernel32")] static extern bool CloseHandle(IntPtr handle);
    [DllImport("ntdll")] static extern int NtQueryInformationProcess(IntPtr process, int which, IntPtr buffer, int size, out int needed);

    static readonly object Lock = new object();
    static readonly Dictionary<uint, Started> Processes = new Dictionary<uint, Started>();
    static readonly List<Started> New = new List<Started>();
    static readonly List<Shown> Windows = new List<Shown>();
    static readonly Dictionary<IntPtr, Shown> Open = new Dictionary<IntPtr, Shown>();
    // Not a set: that would need another library.
    static readonly Dictionary<IntPtr, bool> Before = new Dictionary<IntPtr, bool>();
    static volatile bool running;
    static Thread thread;

    /// What is open now does not count.
    public static void Start()
    {
        lock (Lock)
        {
            Windows.Clear(); New.Clear(); Open.Clear(); Before.Clear(); Processes.Clear();
        }
        LookAtProcesses();
        New.Clear();
        EnumWindows(delegate(IntPtr window, IntPtr more) { if (IsWindowVisible(window)) Before[window] = true; return true; }, IntPtr.Zero);
        running = true;
        thread = new Thread(Run);
        thread.IsBackground = true;
        thread.Priority = ThreadPriority.AboveNormal;
        thread.Start();
    }

    public static void Stop() { running = false; if (thread != null) thread.Join(); }

    public static Shown[] Seen() { lock (Lock) return Windows.ToArray(); }

    /// The text in a message box of the system, and closes it. Null if there is none.
    public static string CloseBox(string title)
    {
        return CloseBox(title, false);
    }

    /// Also used to check a Yes/No question without opening the offered URL.
    public static string CloseBox(string title, bool answerNo)
    {
        IntPtr box = FindWindow("#32770", title);
        if (box == IntPtr.Zero || !IsWindowVisible(box)) return null;
        IntPtr no = GetDlgItem(box, 7);
        if (answerNo && (no == IntPtr.Zero || GetDlgItem(box, 6) == IntPtr.Zero)) return null;
        // 65535 is the text, WM_GETTEXT asks for it and WM_CLOSE closes.
        var text = new StringBuilder(4000);
        SendMessageW(GetDlgItem(box, 65535), 13, new IntPtr(text.Capacity), text);
        if (answerNo) PostMessage(box, 0x0111, new IntPtr(7), no); // WM_COMMAND, IDNO
        else PostMessage(box, 16, IntPtr.Zero, IntPtr.Zero);
        return text.ToString();
    }

    /// Also what ended meanwhile.
    public static Started[] Programs() { lock (Lock) return New.ToArray(); }

    static void Run()
    {
        while (running)
        {
            lock (Lock) { LookAtProcesses(); LookAtWindows(); }
            Thread.Sleep(5);
        }
    }

    static void LookAtProcesses()
    {
        IntPtr list = CreateToolhelp32Snapshot(2, 0);
        var entry = new Entry();
        entry.Size = (uint)Marshal.SizeOf(typeof(Entry));
        for (bool more = Process32FirstW(list, ref entry); more; more = Process32NextW(list, ref entry))
        {
            Started known;
            // The system gives the number of a process that has ended to another one.
            if (Processes.TryGetValue(entry.Id, out known) && known.Name == entry.File && known.Parent == entry.Parent) continue;
            var started = new Started { Time = DateTime.Now, Id = entry.Id, Parent = entry.Parent, Name = entry.File, Line = LineOf(entry.Id) };
            Processes[entry.Id] = started;
            New.Add(started);
        }
        CloseHandle(list);
    }

    /// The codes in links open the program, so they are left out.
    static string LineOf(uint id)
    {
        IntPtr process = OpenProcess(0x1000, false, id);
        if (process == IntPtr.Zero) return "";
        IntPtr buffer = Marshal.AllocHGlobal(65536);
        try
        {
            int needed;
            if (NtQueryInformationProcess(process, 60, buffer, 65536, out needed) != 0) return "";
            var text = (Text)Marshal.PtrToStructure(buffer, typeof(Text));
            string line = text.Buffer == IntPtr.Zero ? "" : Marshal.PtrToStringUni(text.Buffer, text.Length / 2);
            return Regex.Replace(line, @"code=[^&\s""]+", "code=...");
        }
        finally { Marshal.FreeHGlobal(buffer); CloseHandle(process); }
    }

    static void LookAtWindows()
    {
        var visible = new Dictionary<IntPtr, bool>();
        EnumWindows(delegate(IntPtr window, IntPtr more)
        {
            if (!IsWindowVisible(window)) return true;
            visible[window] = true;
            if (Before.ContainsKey(window)) return true;
            Shown shown;
            if (!Open.TryGetValue(window, out shown)) { shown = Describe(window); Open[window] = shown; Windows.Add(shown); }
            // Titles often come a moment later.
            string title = TitleOf(window);
            if (title != "") shown.Title = title;
            return true;
        }, IntPtr.Zero);
        foreach (var window in new List<IntPtr>(Open.Keys))
        {
            if (visible.ContainsKey(window)) continue;
            Open[window].Lasted = (Stopwatch.GetTimestamp() - Open[window].Since) * 1000 / Stopwatch.Frequency;
            Open.Remove(window);
        }
        // One that was hidden and comes back is news.
        foreach (var window in new List<IntPtr>(Before.Keys))
            if (!visible.ContainsKey(window)) Before.Remove(window);
    }

    static string TitleOf(IntPtr window)
    {
        var text = new StringBuilder(300);
        GetWindowText(window, text, 300);
        return text.ToString();
    }

    static Shown Describe(IntPtr window)
    {
        var name = new StringBuilder(300);
        GetClassName(window, name, 300);
        uint id;
        GetWindowThreadProcessId(window, out id);
        int cloaked;
        if (DwmGetWindowAttribute(window, 14, out cloaked, 4) != 0) cloaked = 0;
        string kind = name.ToString();
        var chain = new StringBuilder();
        Started process;
        string program = "";
        uint at = id;
        for (int step = 0; step < 12 && Processes.TryGetValue(at, out process); step++)
        {
            if (step == 0) program = process.Name;
            chain.Append(step == 0 ? "" : " <- ").Append(process.Name).Append(" (").Append(process.Id).Append(") ").Append(process.Line);
            if (process.Parent == at || process.Parent == 0) break;
            at = process.Parent;
        }
        return new Shown
        {
            Time = DateTime.Now, Since = Stopwatch.GetTimestamp(), Kind = kind, Title = "", Program = program,
            Chain = chain.ToString(), State = (IsIconic(window) ? "minimized " : "") + (cloaked != 0 ? "cloaked" : ""),
            // The two that show a console, of the system and of Windows Terminal.
            IsConsole = cloaked == 0 && (kind == "ConsoleWindowClass" || kind == "CASCADIA_HOSTING_WINDOW_CLASS"),
        };
    }
}
