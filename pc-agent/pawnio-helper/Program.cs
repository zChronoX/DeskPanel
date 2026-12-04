using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Net;
using System.Net.Sockets;
using System.Text;
using LibreHardwareMonitor.Hardware;

/*
 * Helper leggero per temperatura CPU tramite LibreHardwareMonitor + PawnIO.
 * Viene avviato dall'agent Rust SOLO quando l'utente abilita il toggle PawnIO
 * e si chiude immediatamente quando riceve "quit" o quando viene spento il toggle,
 * rilasciando il driver PawnIO (computer.Close()).
 */
internal static class Program
{
    private sealed class CpuVisitor : IVisitor
    {
        public void VisitComputer(IComputer computer) => computer.Traverse(this);
        public void VisitHardware(IHardware hardware)
        {
            if (hardware.HardwareType == HardwareType.Cpu)
            {
                hardware.Update();
                foreach (var sub in hardware.SubHardware)
                    sub.Accept(this);
            }
        }
        public void VisitSensor(ISensor sensor) { }
        public void VisitParameter(IParameter parameter) { }
    }

    /*
     * Priorita' del sensore: 0 = temperatura del processore intero (AMD "Core (Tctl/Tdie)",
     * Intel "CPU Package"), 1 = altri sensori "CPU"/"Core Max", 2 = qualsiasi altra temperatura CPU.
     * Prima si fermava al primo sensore con "CPU" nel nome, che su Intel puo' essere un singolo core.
     */
    private static int SensorRank(string nm)
    {
        if (nm.Contains("Tctl", StringComparison.OrdinalIgnoreCase) ||
            nm.Contains("Package", StringComparison.OrdinalIgnoreCase))
            return 0;
        if (nm.Contains("Core Max", StringComparison.OrdinalIgnoreCase) ||
            nm.Contains("CPU", StringComparison.OrdinalIgnoreCase))
            return 1;
        return 2;
    }

    private static float? ReadCpuTemp(Computer comp, CpuVisitor visitor)
    {
        comp.Accept(visitor);
        float? best = null;
        int bestRank = int.MaxValue;
        foreach (var hw in comp.Hardware)
        {
            if (hw.HardwareType != HardwareType.Cpu) continue;
            foreach (var s in hw.Sensors)
            {
                if (s.SensorType != SensorType.Temperature || !s.Value.HasValue) continue;
                float v = s.Value.Value;
                if (v <= 0f || v >= 130f) continue;
                int rank = SensorRank(s.Name ?? "");
                if (rank < bestRank)
                {
                    best = v;
                    bestRank = rank;
                    if (rank == 0) return best;
                }
            }
        }
        return best;
    }

    /* Chiude l'helper (e rilascia PawnIO) se l'agent che l'ha avviato non e' piu' in esecuzione */
    private static void StartParentWatchdog(int parentPid, Computer computer)
    {
        var t = new Thread(() =>
        {
            while (true)
            {
                Thread.Sleep(2000);
                bool alive;
                try
                {
                    using var p = Process.GetProcessById(parentPid);
                    try { alive = !p.HasExited; }
                    catch { alive = true; } // permessi insufficienti per interrogarlo: lo consideriamo vivo
                }
                catch (ArgumentException)
                {
                    alive = false; // nessun processo con quel PID: l'agent e' terminato
                }
                catch
                {
                    alive = true;
                }
                if (!alive)
                {
                    try { computer.Close(); } catch { }
                    Environment.Exit(0);
                }
            }
        }) { IsBackground = true };
        t.Start();
    }

    /*
     * Avvio dall'attivita' pianificata "DeskPanel CPU Temp": la riga di comando e' fissa, quindi
     * il PID dell'agent arriva da un file scritto dall'agent subito prima di "schtasks /run".
     */
    private static int ReadPidFile(string path)
    {
        try
        {
            string txt = File.ReadAllText(path).Trim();
            return int.TryParse(txt, NumberStyles.Integer, CultureInfo.InvariantCulture, out int pid) ? pid : 0;
        }
        catch
        {
            return 0;
        }
    }

    public static int Main(string[] args)
    {
        int port = 8767;
        int parentPid = 0;
        bool once = false;
        for (int i = 0; i < args.Length; i++)
        {
            if (args[i] == "--once") once = true;
            else if (args[i] == "--port" && i + 1 < args.Length && int.TryParse(args[i + 1], out int p)) port = p;
            else if (args[i] == "--parent-pid" && i + 1 < args.Length && int.TryParse(args[i + 1], out int pp)) parentPid = pp;
            else if (args[i] == "--parent-pid-file" && i + 1 < args.Length) parentPid = ReadPidFile(args[i + 1]);
        }

        var computer = new Computer { IsCpuEnabled = true };
        var visitor = new CpuVisitor();

        try
        {
            computer.Open();
            if (once)
            {
                float? t = ReadCpuTemp(computer, visitor);
                Console.WriteLine(t.HasValue
                    ? t.Value.ToString("0.0", CultureInfo.InvariantCulture)
                    : "null");
                return t.HasValue ? 0 : 2;
            }

            if (parentPid > 0)
            {
                StartParentWatchdog(parentPid, computer);
            }

            using var listener = new TcpListener(IPAddress.Loopback, port);
            listener.Start();

            bool running = true;
            while (running)
            {
                using var client = listener.AcceptTcpClient();
                client.ReceiveTimeout = 5000;
                using var stream = client.GetStream();
                using var reader = new StreamReader(stream, Encoding.UTF8);
                using var writer = new StreamWriter(stream, new UTF8Encoding(false)) { AutoFlush = true };

                string? line;
                while ((line = reader.ReadLine()) != null)
                {
                    string cmd = line.Trim();
                    if (cmd == "quit")
                    {
                        writer.WriteLine("bye");
                        running = false;
                        break;
                    }
                    float? t = ReadCpuTemp(computer, visitor);
                    writer.WriteLine(t.HasValue
                        ? t.Value.ToString("0.0", CultureInfo.InvariantCulture)
                        : "null");
                }
            }
        }
        catch (Exception ex)
        {
            Console.Error.WriteLine($"[cpu_temp_helper] {ex.Message}");
            return 1;
        }
        finally
        {
            try { computer.Close(); } catch { }
        }
        return 0;
    }
}
