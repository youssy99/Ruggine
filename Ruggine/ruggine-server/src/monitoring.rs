use std::fs::OpenOptions;
use std::io::Write;
use tokio::time::{interval, Duration};
use sysinfo::{System, Pid};
use chrono::{DateTime, Utc};
use log::{info, error};

pub struct CpuMonitor {
    system: System,
    log_file: String,
}

impl CpuMonitor {
    pub fn new(log_file: String) -> Self {
        let mut system = System::new_all();
        system.refresh_all();
        
        Self {
            system,
            log_file,
        }
    }

    pub async fn start_monitoring(mut self) {
        let mut interval_timer = interval(Duration::from_secs(120)); // 2 minuti
        
        loop {
            interval_timer.tick().await;
            
            if let Err(e) = self.log_cpu_usage().await {
                error!("Errore durante il logging del CPU: {}", e);
            }
        }
    }

    async fn log_cpu_usage(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        // Aggiorna le informazioni del sistema
        self.system.refresh_all();
        
        // std::process::id() restituisce u32 del processo corrente trasformato in PID 
        let current_pid = Pid::from_u32(std::process::id()); 
        
        
        let (cpu_usage, server_memory) = if let Some(process) = self.system.process(current_pid) {
            (process.cpu_usage(), process.memory())
        } else {
            (0.0, 0)
        };
        
        
        let total_cpu_usage = self.system.global_cpu_info().cpu_usage();
        
       
        let now: DateTime<Utc> = Utc::now();
        let timestamp = now.format("%Y-%m-%d %H:%M:%S UTC");
        
        
        let log_message = format!(
            "[{}] CPU Usage - Processo Server: {:.2}%, CPU Totale Sistema: {:.2}%, Memoria Server: {} KB\n",
            timestamp,
            cpu_usage,
            total_cpu_usage,
            server_memory
        );
        
        
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.log_file)?;
        
        file.write_all(log_message.as_bytes())?;
        file.flush()?;
        
        info!("CPU usage logged: Server process {:.2}%, Total system {:.2}%, Server memory: {} KB", 
              cpu_usage, total_cpu_usage, server_memory);
        
        Ok(())
    }
} 